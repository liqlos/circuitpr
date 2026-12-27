"""Build paired, answer-free review tasks from pinned Rust sources using CircuitPR."""
import argparse
import json
import os
from pathlib import Path
from subprocess import check_output

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / ".tools/pr-lab/packets"
BIN = Path(os.environ.get("CIRCUIT_BIN", ROOT / "target/debug/circuit")).resolve()
RAT = "ratatui-core/src/terminal/"

# Both conditions use precisely the same contracts and function selections.
CASES = {
    "T": {
        "repo": "tokio-rs/tokio", "pr": 8918,
        "sha": ["52b4ac7a93078a1f6de32de5150166e73876d440", "82a92331abf6e5e40d4b2b8b9f9a88d676626418"],
        "entry": ["tokio/src/runtime/scheduler/multi_thread/mod.rs#block_on_unhandled_panic@poll_fn"],
        "contract": "В режиме ShutdownRuntime необработанная паника фоновой задачи останавливает рантайм. Дальнейшие вызовы block_on должны паниковать. Здесь один опрос внутри block_on. Ready(Some(v)) возвращает v клиенту, Ready(None) вызывает панику, Pending ожидает пробуждения. is_unhandled_panic читает флаг остановки. Регистрация возвращает None при остановке. Вне этого фрагмента охранный объект снимает регистрацию при выходе. Рассмотрите только состояния, стабильные в течение одного опроса.",
    },
    "D": {
        "repo": "chronotope/chrono", "pr": 1337,
        "sha": ["addcf663c0a6732b06516c43098b675431990ced", "ae695a412ce8682639b461b3a521579729379e4e"],
        "entry": ["src/duration.rs#Duration::new"],
        "contract": "Duration::new(secs: i64, nanos: u32) должен вернуть исходную пару в Some, если она нормализована и входит в диапазон от MIN до MAX включительно, иначе None. Нормализованная доля секунды удовлетворяет 0 ≤ nanos < 10⁹. MIN = (−9223372036854776, 193000000), MAX = (9223372036854775, 807000000).",
    },
    "V": {
        "repo": "ratatui/ratatui", "pr": 2485,
        "sha": ["cfe06d47bf49ee8af1d84a7294d7c974c18feb86", "b599254609911b51b5a187f0600968c229c613bb"],
        "entry": [RAT+"resize.rs#Terminal::resize", RAT+"buffers.rs#Terminal::clear_viewport", RAT+"inline.rs#compute_inline_size"],
        "contract": "resize пересчитывает область, очищает её и готовит следующий draw. Для Inline нужно по возможности сохранить относительное положение курсора внутри области. Для Fixed и Fullscreen в resize нельзя полагаться на доступность чтения курсора. set_viewport_area обновляет область и размеры буферов. last_known_cursor_pos хранит последнюю известную приложению позицию. В TestBackend очистка AfterCursor не сдвигает курсор. Рассматриваем обычные ненулевые размеры, успешные вызовы и изменение высоты.",
    },
    "N": {
        "repo": "uutils/coreutils", "pr": 17705,
        "sha": ["3e8225138fa447bc2b4c04a296bfc3f8fccbf27e", "348f7202b90c7a65d52e9f011061460dea794b2e"],
        "entry": ["src/uu/pr/src/pr.rs#recreate_arguments"],
        "contract": "До передачи токенов в clap pr раскрывает опции и отделяет служебные операнды. У -n разделитель и ширина необязательны. В форме -n=3 знак равенства — сам разделитель, затем ширина 3. Голый -n перед обычным именем файла должен использовать ширину по умолчанию 5, сохраняя позицию файла. -t самостоятелен, -- заканчивает разбор опций. Рассматриваем токены UTF-8 без формы -e. Переменная arguments хранит преобразованный список.",
    },
    "I": {
        "repo": "rust-itertools/itertools", "pr": 1086,
        "sha": ["8e4550c5192013651a7b1852bccb5ba932ceebf1", "6038583b774d8ee4f88872e7806d2d9b7789f01f"],
        "entry": ["src/array_impl.rs#circular_array_windows", "src/array_impl.rs#CircularArrayWindows::next"],
        "extra": [["src/array_impl.rs#CircularArrayWindowsInner::new","src/array_impl.rs#CircularArrayWindowsInner::read_item","src/array_impl.rs#CircularArrayWindowsInner::make_window","src/array_impl.rs#CircularArrayWindows::len"],[]],
        "contract": "circular_array_windows по конечной последовательности должен выдавать ровно одно окно длины N на каждый исходный элемент, циклически дополняя конец началом. N ≥ 1. Вход — обычный итератор массива, сообщающий точное число оставшихся элементов. Если в представленных методах есть len, адаптер реализует ExactSizeIterator, иначе применяется стандартный size_hint. Приведены пользовательские методы этого адаптера из выбранной версии.",
    },
}

def prepare(case, variant, offline):
    repo, sha = case["repo"], case["sha"][variant]
    location = CACHE / sha
    entries = case["entry"] + case.get("extra", [[], []])[variant]
    for entry in entries:
        path, name = entry.split("#")
        dst = location / path
        if not dst.exists():
            if offline:
                raise FileNotFoundError(dst)
            dst.parent.mkdir(parents=True, exist_ok=True)
            data = check_output(["gh","api",f"repos/{repo}/contents/{path}?ref={sha}","-H","Accept: application/vnd.github.raw+json"])
            dst.write_bytes(data)
    return location, entries

def packets(case, variant, offline):
    location, entries = prepare(case, variant, offline)
    args = [BIN, "-C", location, "flow", "--context", case["contract"]]
    for entry in entries:
        args.extend(["--entry",entry])
    reading = json.loads(check_output(args + ["--json"]))
    code = [case["contract"]]
    model = [case["contract"]]
    outlines = check_output(args).decode().strip().split("\n\n")[1:-1]
    if len(outlines) != len(entries):
        raise ValueError(f"Missing outline {entries}")
    for section, outline in zip(reading["after"], outlines):
        part = section["flow"]
        src = section["source"].splitlines()
        text = "\n".join(f"{part['start']+i}  {line}" for i,line in enumerate(src))
        code.append(part["name"]+"\n"+text)
        model.append(outline.split(" · ",1)[1])
    return ["\n\n".join(code),"\n\n".join(model)]

def prepare_set(offline):
    data = {k:[packets(case,i,offline) for i in range(2)] for k,case in CASES.items()}
    out = CACHE / "blind"
    out.mkdir(exist_ok=True)
    key = {}
    # Each session sees one version of each task. Mirror pairs share order and version.
    orders = ["VINTD","NDTVI","DITVN","TVNDI"]
    for i,order in enumerate(orders):
        for arm in range(2):
            name = f"set-{2*i+arm+1:02}"
            rows = []
            key[name] = []
            for j,k in enumerate(order):
                version = (list(CASES).index(k) + i) % 2
                view = arm ^ (j % 2) ^ ((i//2) % 2)
                rows.append(f"## Задача {j+1}\n\n"+data[k][version][view])
                key[name].append([k,version,view])
            (out/(name+".txt")).write_text("\n\n".join(rows)+"\n")
    (CACHE/"key.json").write_text(json.dumps(key,indent=2))
    return key

if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--offline",action="store_true")
    opts = p.parse_args()
    key = prepare_set(opts.offline)
    print(f"{len(key)} packets, {sum(map(len,key.values()))} judgments across {len(CASES)} changes")
