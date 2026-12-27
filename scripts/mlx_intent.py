import argparse
import contextlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys


def local_model():
    override = os.environ.get("CIRCUIT_MLX_MODEL")
    if override:
        path = Path(override).expanduser().resolve()
    else:
        root = Path.home() / ".cache/huggingface/hub/models--Qwen--Qwen3.5-2B"
        revision = (root / "refs/main").read_text().strip()
        if not re.fullmatch(r"[0-9a-f]{40}", revision):
            raise ValueError("Invalid local model revision")
        path = root / "snapshots" / revision
    if not (path / "config.json").is_file():
        raise ValueError("Local model configuration not found")
    return path


def focus(request):
    """Use a developer selection or a unique name in the text to limit editing."""
    text = re.sub(r"(?<=\d)[ _\u00a0\u202f](?=\d{3}(?:\D|$))", "", request["text"])
    request = dict(request, text=text)
    blocks = request.get("blocks", [])
    if request.get("node"):
        chosen = [b for b in blocks if b["id"] == request["node"]]
        binding = request.get("binding")
        if len(chosen) == 1 and binding in chosen[0].get("rules", {}):
            rules = chosen[0]["rules"]
            if not any(re.search(r"\b" + re.escape(k) + r"\b", rules[binding]) for k in rules):
                chosen = [dict(chosen[0], rules={binding: rules[binding]})]
        return dict(request, blocks=chosen)
    def words(text):
        return {w for w in re.findall(r"[^\W\d_]+", text.casefold()) if len(w) > 3}
    def mentions(name):
        # A hint for inflected Russian names. Ambiguous hits stay unselected.
        return any(x == y or (min(len(x),len(y)) >= 5 and x[:5] == y[:5])
                   for x in words(name) for y in query)
    query = words(request["text"])
    candidates = [b for b in blocks if mentions(b.get("name", "") + " " + b["id"])]
    if not candidates:
        terms = request.get("terms", {})
        candidates = [b for b in blocks if any(mentions(terms.get(b["id"] + "#" + key, terms.get(key, key)))
                      for key in b.get("rules", {}))]
    if len(candidates) != 1:
        return request
    block = candidates[0]
    request = dict(request, node=block["id"], blocks=candidates)
    rules = block.get("rules", {})
    selected = []
    if re.search(r"\b(?:порог|границ|строго|равенств|включительн|ровно|threshold|strict|inclusive|exclusive)", request["text"], re.I):
        selected = [key for key, expr in rules.items() if re.search(r"<=|>=|==|!=|<|>", expr)]
    if not selected:
        numbers = set(re.findall(r"\b\d+\b", request["text"]))
        selected = [k for k, v in rules.items() if numbers.intersection(re.findall(r"\b\d+", v))]
    if len(selected) == 1:
        request["binding"] = selected[0]
    return request


def messages_for(request):
    instructions = (
        "Ты переводишь просьбы разработчика в изменения формул. Ответ только JSON. "
        "Сохраняй имена из входа. Для правки используй op=set, node=ID блока, "
        "binding=имя правила, formula=новое выражение. Можно менять несколько правил. "
        "Если просят создать новую функцию, не меняй существующие блоки. "
        "Для новой функции op=create, node=новый латинский ID, name=русское имя, "
        "input=имя входа, type=тип, formula=выражение. Один вход и выход одного типа. "
        "Меняй только нужное правило. Сохраняй ссылки на другие правила, без подстановки других выражений. "
        "При изменении поведения на равенстве сохрани поведение выше и ниже порога. "
        "Если достаточно сменить знак сравнения, не добавляй if. "
        "Для строгой границы >= меняется на >, "
        "а <= на <. При изменении числа в правиле оставляй сравнение и имя переменной. "
        "Синтаксис if(условие,да,нет), min(a,b), max(a,b), + - * / и сравнения. "
        "Если нет конкретной правки, верни объект с вопросом в поле question. "
        "Никогда не возвращай пустой changes."
    )
    examples = [
        ("Разреши вход только при возрасте строго больше 18", "access::check", "allowed",
         {"age": "u32"}, {"allowed": "(age >= 18u32)"}, "age > 18"),
        ("Масса должна быть меньше лимита, равенство запрети", "cargo::admit", "ok",
         {"sum": "u32", "limit": "u32"}, {"ok": "(sum <= limit)"}, "sum < limit"),
        ("Увеличь множитель до 3", "price::calculate", "price",
         {"count": "u32"}, {"price": "count * 2"}, "count * 3"),
        ("Подними порог до 8 миллионов", "tax::rate", "high",
         {"income": "u32"}, {"high": "(income >= 5000000u32)"}, "income >= 8000000"),
    ]
    messages = [{"role": "system", "content": instructions}]
    for text, node, binding, inputs, rules, formula in examples:
        example = {"text": text, "node": node, "binding": binding,
                   "blocks": [{"id": node, "inputs": inputs, "rules": rules}]}
        answer = {"changes": [{"op": "set", "node": node,
                               "binding": binding, "formula": formula}]}
        messages.extend([
            {"role": "user", "content": json.dumps(example, ensure_ascii=False)},
            {"role": "assistant", "content": json.dumps(answer, ensure_ascii=False)},
        ])
    sample_blocks = [{"id": "tax::rate", "name": "Налог", "inputs": {"income": "u32"},
                      "rules": {"high": "income >= 5000000"}}]
    messages.extend([
        {"role": "user", "content": json.dumps({"text": "Создай функцию double: удвоить число", "node": "tax::rate", "binding": "high", "blocks": sample_blocks}, ensure_ascii=False)},
        {"role": "assistant", "content": json.dumps({"changes": [{"op": "create", "node": "double", "name": "Удвоение", "input": "value", "type": "u32", "formula": "value * 2"}]}, ensure_ascii=False)},
        {"role": "user", "content": json.dumps({"text": "Создай функцию decrease: вычесть 10, но не ниже нуля", "node": "tax::rate", "binding": "high", "blocks": sample_blocks}, ensure_ascii=False)},
        {"role": "assistant", "content": json.dumps({"changes": [{"op": "create", "node": "decrease", "name": "Уменьшение", "input": "value", "type": "u32", "formula": "if(value >= 10, value - 10, 0)"}]}, ensure_ascii=False)},
        {"role": "user", "content": json.dumps({"text": "Сделай лучше", "node": "tax::rate", "binding": "high", "blocks": sample_blocks}, ensure_ascii=False)},
        {"role": "assistant", "content": json.dumps({"question": "Какое правило и как нужно изменить?"}, ensure_ascii=False)},
    ])
    if not request.get("node"):
        for message in messages:
            if message["role"] == "user":
                example = json.loads(message["content"])
                example.pop("node", None)
                example.pop("binding", None)
                message["content"] = json.dumps(example, ensure_ascii=False)
    prompt = {k: request[k] for k in ("text", "node", "binding") if k in request}
    prompt["blocks"] = [{k: b[k] for k in ("id", "name", "inputs", "rules") if k in b}
                        for b in request.get("blocks", []) if not b.get("manual")]
    messages.append({"role": "user", "content": json.dumps(prompt, ensure_ascii=False, separators=(",", ":"))})
    return messages


def extract_json(text):
    text = text.strip()
    if text.startswith("```"):
        text = re.sub(r"^\`\`\`(?:json)?\s*", "", text)
    value, _ = json.JSONDecoder().raw_decode(text)
    if not isinstance(value, dict):
        raise ValueError("Expected JSON object")
    return value


def normalize(result, request):
    if isinstance(result.get("question"), str) and result["question"].strip():
        return {"question": result["question"].strip()}
    changes = result.get("changes")
    if changes == []:
        return {"question": "Какое правило и как нужно изменить?"}
    if not isinstance(changes, list) or not changes:
        raise ValueError("Invalid change list")
    blocks = {b["id"]: b for b in request.get("blocks", [])}
    output = []
    seen = set()
    compact = lambda value: re.sub(r"\s+", "", value)
    for change in changes:
        if not isinstance(change, dict):
            raise ValueError("Invalid change")
        op = change.get("op")
        node = change.get("node")
        formula = change.get("formula")
        if not isinstance(formula, str) or not formula.strip():
            raise ValueError("Invalid formula")
        if op == "set":
            binding = change.get("binding")
            if not request.get("node"):
                return {"question": "Какое правило изменить? Укажите название блока или выберите его на схеме."}
            if node != request["node"] or (request.get("binding") and binding != request["binding"]):
                return {"question": "Уточните правило внутри выбранного блока."}
            if node not in blocks or blocks[node].get("manual") or binding not in blocks[node].get("rules", {}):
                raise ValueError("Unknown rule")
            if compact(formula) == compact(blocks[node]["rules"][binding]):
                continue
            key = (node, binding)
            cleaned = {"op": op, "node": node, "binding": binding, "formula": formula}
        elif op == "create":
            if not isinstance(node, str) or not re.fullmatch(r"[a-zA-Z_][a-zA-Z_0-9]*", node) or node in blocks:
                raise ValueError("Invalid new function")
            name, arg, ty = (change.get(k) for k in ("name", "input", "type"))
            if not isinstance(name, str) or not isinstance(arg, str) or not re.fullmatch(r"[a-zA-Z_][a-zA-Z_0-9]*", arg):
                raise ValueError("Invalid function name or input")
            if ty not in ("bool", "u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64"):
                raise ValueError("Invalid type")
            key = (node, "")
            cleaned = {"op": op, "node": node, "name": name, "input": arg, "type": ty, "formula": formula}
        else:
            raise ValueError("Unknown operation")
        if key in seen:
            raise ValueError("Duplicate rule")
        seen.add(key)
        output.append(cleaned)
    if not output:
        return {"question": "Какое правило и как нужно изменить?"}
    updated = {(c["node"], c["binding"]): c["formula"] for c in output if c["op"] == "set"}
    kept = []
    for change in output:
        if change["op"] == "set":
            node, binding = change["node"], change["binding"]
            original = compact(blocks[node]["rules"][binding])
            formula = compact(change["formula"])
            for other_binding, old_formula in blocks[node]["rules"].items():
                if other_binding == binding:
                    continue
                old = compact(old_formula)
                new = compact(updated.get((node, other_binding), old_formula))
                if not re.search(r"\b" + re.escape(other_binding) + r"\b", original):
                    continue
                for expression in (old, new):
                    pattern = r"(?<=[(,])" + re.escape(expression) + r"(?=[,)])"
                    change["formula"] = re.sub(pattern, other_binding, compact(change["formula"]))
            if compact(change["formula"]) == original:
                continue
            rules = blocks[node]["rules"]
            for name in rules:
                ref = r"\b" + re.escape(name) + r"\b"
                if re.search(ref, rules[binding]) and not re.search(ref, change["formula"]):
                    label = request.get("terms", {}).get(name, name)
                    return {"question": f"Предложение перестало учитывать правило «{label}». Что именно должно измениться?"}
        kept.append(change)
    return {"changes": kept} if kept else {"question": "Какое правило и как нужно изменить?"}


def offline():
    os.environ.update({
        "HF_HUB_OFFLINE": "1",
        "TRANSFORMERS_OFFLINE": "1",
        "HF_DATASETS_OFFLINE": "1",
        "HF_HUB_DISABLE_TELEMETRY": "1",
        "TOKENIZERS_PARALLELISM": "false",
    })


def load_local():
    offline()
    from mlx_lm import load
    return load(str(local_model()), tokenizer_config={"trust_remote_code": False})


def infer(model, tokenizer, request, max_tokens=None):
    from mlx_lm import stream_generate
    from mlx_lm.sample_utils import make_sampler
    if not isinstance(request, dict) or not isinstance(request.get("text"), str):
        raise ValueError("Invalid request")
    request = focus(request)
    prompt = tokenizer.apply_chat_template(
        messages_for(request), tokenize=False, add_generation_prompt=True, enable_thinking=False
    )
    config = getattr(model, "args", None)
    args = getattr(config, "text_config", config)
    context = args.get("max_position_embeddings") if isinstance(args, dict) else getattr(args, "max_position_embeddings", None)
    if not context:
        context = getattr(tokenizer, "model_max_length", None)
        # Hugging Face may report a sentinel larger than the address space.
        if not isinstance(context, int) or not 0 < context <= sys.maxsize:
            context = None
    if not context and max_tokens is None:
        raise ValueError("У модели не указан размер контекста. Задайте --max-tokens.")
    if context:
        remaining = context - len(tokenizer.encode(prompt, add_special_tokens=False))
        if remaining <= 0:
            raise ValueError(f"Запрос после выбора блока не помещается в контекст ({context} токенов)")
        max_tokens = remaining if max_tokens is None else min(remaining, max_tokens)
    if max_tokens <= 0:
        raise ValueError("Нужен положительный --max-tokens")
    result = ""
    for response in stream_generate(
        model, tokenizer, prompt, max_tokens=max_tokens, sampler=make_sampler(temp=0.0)
    ):
        result += response.text
        try:
            parsed = extract_json(result)
        except ValueError:
            continue
        reply = normalize(parsed, request)
        if "revision" in request and "changes" in reply:
            reply["revision"] = request["revision"]
        return reply
    raise ValueError("Model did not return a JSON object")


def main():
    parser = argparse.ArgumentParser(description="Текстовое предложение для CircuitPR. Без применения.")
    parser.add_argument("-C", "--root", type=Path, default=Path("."))
    parser.add_argument("--bin", type=Path, default=Path(__file__).resolve().parents[1]/"target/release/circuit")
    parser.add_argument("--html", type=Path)
    parser.add_argument("--max-tokens", type=int, help="Бюджет ответа. По умолчанию до первого объекта JSON в пределах контекста модели")
    parser.add_argument("--expect", type=Path)
    parser.add_argument("--out", type=Path)
    parser.add_argument("text", nargs="?")
    args = parser.parse_args()
    offline()
    try:
        command = [args.bin, "-C", args.root]
        if args.text is None:
            if args.html or args.out or args.expect:
                parser.error("Укажите текст правки для подготовки предложения")
            request = json.load(sys.stdin)
        else:
            request = json.loads(subprocess.check_output(command + ["inspect","--agent"]))
            request["text"] = args.text
        if not isinstance(request, dict) or not isinstance(request.get("text"), str):
            raise ValueError("Invalid request")
        with contextlib.redirect_stdout(sys.stderr):
            model, tokenizer = load_local()
            parsed = infer(model, tokenizer, request, args.max_tokens)
        if args.text is None:
            print(json.dumps(parsed, ensure_ascii=False, separators=(",", ":")))
        elif "question" in parsed:
            print(parsed["question"])
            return 2
        else:
            command.extend(["sync","--changes","-","--brief"])
            for flag, path in (("--html",args.html),("--expect",args.expect),("--out",args.out)):
                if path is not None:
                    command.extend([flag,path])
            return subprocess.run(command, input=json.dumps(parsed).encode()).returncode
    except Exception as error:
        print(f"Local model: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
