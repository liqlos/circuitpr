"""Replay the timing arithmetic from Embassy PR 7454 on the host."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
PATH = "embassy-stm32/src/wdg/mod.rs"
REVISIONS = {
    "1aabf61408d2ccbff7a9b5958d8d109302611602": "7c689010c88a7233b1b946817929a6f32c3167c34d39be9998cacfad09daf8a8",
    "42fdd49275af36d98e11281142fa24faf17a6e3f": "5e947faf0fa1a057ff731a79e121f3f9da20cfe4c47c7efa7f32e265b6ccfe8b",
}


def source(sha):
    target = HERE.parents[1] / ".tools/pr-lab/gallery" / sha / PATH
    if not target.exists():
        data = subprocess.check_output([
            "gh", "api", "-H", "Accept: application/vnd.github.raw+json",
            f"repos/embassy-rs/embassy/contents/{PATH}?ref={sha}",
        ])
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    data = target.read_bytes()
    if sha256(data).hexdigest() != REVISIONS[sha]:
        raise ValueError(f"Unexpected {PATH} at {sha}")
    return target


def fragment(sha):
    code = source(sha).read_text()
    return code[code.index("const MAX_RL:"):code.index("impl<'d, T: Instance>")]


def run():
    base, head = REVISIONS
    parts = [fragment(x) for x in (base, head)]
    runner = (HERE / "probe.rs").read_text()
    for token, part in zip(["/* BEFORE */", "/* AFTER */"], parts):
        runner = runner.replace(token, part)
    rows = []
    details = []
    with tempfile.TemporaryDirectory() as temp:
        directory = Path(temp)
        src = directory / "main.rs"
        src.write_text(runner)
        exe = directory / "probe"
        for mode in ("yes", "no"):
            subprocess.run(["rustc", "--edition=2024", "-C", "opt-level=2", "-C",
                            f"overflow-checks={mode}", "--cfg", f'checks="{mode}"',
                            str(src), "-o", str(exe)], check=True)
            data = subprocess.check_output([exe], text=True)
            print(mode, data, sep="\n", end="")
            for line in data.splitlines():
                freq, end, count, old, new = line.split()
                assert int(count) == {"32000": 128, "40000": 100}[freq]
                profile = "вкл." if mode == "yes" else "выкл."
                rows.append([f"{int(freq)//1000} кГц · 0–{int(count)-1} мкс · {profile}", old, new])
                high = format(int(end), ",").replace(",", " ")
                details.append(
                    f"rustc -C overflow-checks={mode}. Проверены все целые таймауты 0…{high} мкс, "
                    f"включая ноль. В {count} случаях есть разница. Для остальных значений обе функции "
                    f"дают одинаковый результат. Для каждого таймаута взят первый подходящий делитель "
                    f"от 4 до 256 по алгоритму new. Частота подставлена константой.")
    table = dict(base=base, head=head,
                 scope="Значение reload_value на хосте при двух частотах и двух настройках проверки переполнения. Только строки с различиями. Запись регистра и работа микроконтроллера не проверялись.",
                 columns=["Частота · таймаут · проверка", "До", "После"], rows=rows, details=details)
    (HERE / "observations.json").write_text(json.dumps(table, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    run()
