import json
import time

from mlx_intent import infer, load_local


BLOCKS = [
    {"id": "fees::quote", "name": "Расчёт комиссии", "inputs": {"amount": "u32"},
     "rules": {"upper": "amount >= 5000000", "tariff": "if(upper, 10000, 15000)",
               "fee": "min(amount, tariff)"}},
    {"id": "limits::allows", "name": "Проверка квоты",
     "inputs": {"requested": "u32", "remaining": "u32"},
     "rules": {"result": "requested <= remaining"}},
]

CASES = [
    ("Сделай границу строгой, комиссия 10 тысяч должна действовать только если сумма больше пяти миллионов",
     "fees::quote", "upper", "amount > 5000000"),
    ("Подними порог комиссии до 7 миллионов", "fees::quote", "upper", "amount >= 7000000"),
    ("Для больших сумм сделай комиссию 9000 вместо 10000", "fees::quote", "tariff",
     "if(upper, 9000, 15000)"),
    ("Не разрешай отправлять ровно остаток квоты, только строго меньше",
     "limits::allows", "result", "requested < remaining"),
    ("Создай функцию скидки discount: сумма минус 900, но не ниже нуля", "", "", "create"),
    ("Сделай тут лучше", "", "", "question"),
]


def main():
    start = time.monotonic()
    model, tokenizer = load_local()
    print(f"Load: {time.monotonic() - start:.2f}s")
    passed = 0
    for text, node, binding, expected in CASES:
        request = {"text": text, "node": node, "binding": binding, "blocks": BLOCKS}
        start = time.monotonic()
        try:
            result = infer(model, tokenizer, request)
            changes = result.get("changes", [])
            if expected == "question":
                correct = "question" in result
            elif expected == "create":
                correct = len(changes) == 1 and changes[0]["op"] == "create"
            else:
                correct = (len(changes) == 1 and changes[0]["op"] == "set"
                           and changes[0]["node"] == node and changes[0]["binding"] == binding
                           and "".join(changes[0]["formula"].split()) == "".join(expected.split()))
        except Exception as error:
            result, correct = {"error": str(error)}, False
        passed += correct
        print(f"{'PASS' if correct else 'FAIL'} {time.monotonic() - start:.2f}s {text}")
        print(json.dumps(result, ensure_ascii=False))
    print(f"Passed {passed}/{len(CASES)}. Creation checks the operation only.")


if __name__ == "__main__":
    main()
