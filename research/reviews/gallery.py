"""Build the offline gallery from the pinned PR sources and recorded runs."""
import argparse
import json
from pathlib import Path
import subprocess
from physical.run import QUEUE, JOIN, CHANNEL

ROOT = Path(__file__).resolve().parents[2]
LAB = ROOT / "research/reviews"
DATA = ROOT / ".tools/pr-lab"

def results(folder):
    return json.loads((LAB / folder / "results.json").read_text())

def deep_cases():
    df = results("physical")
    assert [v["sha"] for v in df["queue"]] == list(QUEUE)
    assert df["join_revisions"] == list(JOIN)
    joins = df["joins"]
    def row(title, i):
        return [title] + [" · ".join(joins[i][v]["values"]) for v in ("before", "after")]
    def evidence(i, inputs):
        q = joins[i]
        lines = [inputs, q["sql"], "Ожидалось по тесту · " + " | ".join(q["expected"])]
        for side, label in [("before","До"),("after","После")]:
            entry = q[side]
            lines.append(f"{label} · {' | '.join(entry['values'])}\n{entry['physical_plan']}")
        return "\n\n".join(lines)

    def misses(side):
        return str(sum(q[side]["values"] != q["expected"] for q in joins)) + " из " + str(len(joins))

    utils = "datafusion/physical-plan/src/joins/utils.rs#"
    both = [utils + "estimate_join_cardinality", utils + "estimate_join_statistics"]
    join = dict(slug="join", repo="apache/datafusion", pr=28730, base=JOIN[0], head=JOIN[1],
        title="Почему SUM вернул 10 вместо 20",
        context="В первом запросе десять строк соединяются сами с собой по остатку от деления id на 5. У каждой строки две пары. Оптимизатор подставил сумму единиц до соединения.",
        before_root=DATA / "physical" / JOIN[0], after_root=DATA / "physical" / JOIN[1], original=True,
        before_entries=both, after_entries=both + [utils + "estimate_join_side_column_statistics"],
        observations=dict(scope="Выполнены 13 запросов из тестов PR на обеих сборках DataFusion с Parquet. Сравниваются база и итог PR. В таблице три примера и результат всей серии.",
            columns=["Запрос", "До", "После"], rows=[
                row("SUM по парам с одинаковым id % 5", 5),
                row("Уникальные id · слева и справа", 0),
                row("Уникальные id и u · LIMIT 500", 7),
                ["Ошибочные ответы", misses("before"), misses("after")]],
            details=[
                evidence(5, "Вход · id от 1 до 10. Для каждого остатка в обеих половинах соединения есть две строки. 5 групп × 2 × 2 пары с единицей дают 20."),
                evidence(0, "Слева id = v от 1 до 100, справа id от 1 до 10. Счётчики в порядке SELECT. Совпадают только первые десять id с каждой стороны."),
                evidence(7, "id = u от 1 до 100. Для первых 99 строк ключ k равен 1, для последней 100. У каждого из первых id по 99 совпадений. LIMIT 500 оставляет 5 полных групп и 5 строк шестой группы."),
                "\n\n".join(f"{i}. {q['sql']}\nДо · {' | '.join(q['before']['values'])}\nПосле · {' | '.join(q['after']['values'])}\nОжидалось · {' | '.join(q['expected'])}" for i,q in enumerate(joins,1))]),
        steps=[
            ("Оценить размер результата", "Строки при соединении могут исчезнуть или повториться. Для оценки нужны обе стороны.", 1, "estimate_join_cardinality(join_type,"),
            ("Пересчитать статистику столбцов", "Для левой и правой стороны учитываются совпадения ключей, сохранённые строки и добавленные NULL.", 0, "let mut left_column_statistics ="),
            ("Снять признак точности", "Когда сумма известна только для входа, брать её как готовый ответ нельзя. В новом плане SUM вычисляется по строкам соединения.", 2, "std::mem::take(column_stats).to_inexact()")],
        discussion="https://github.com/apache/datafusion/pull/28730#discussion_r5058120743")
    queue = dict(slug="queue", repo="apache/datafusion", pr=27896, base=QUEUE[0], head=QUEUE[1],
        title="Четыре пакета остались в памяти после выгрузки",
        context="Четыре задачи произвели восемь пакетов данных. Очередь заполнена. Пока отправители ждут свободного места, последние пакеты уже записаны на диск.",
        before_root=DATA / "physical" / QUEUE[0], after_root=DATA / "physical" / QUEUE[1], original=True,
        before_entries=[CHANNEL + "#CoalescePartitionsExec::execute"], after_entries=[CHANNEL + "#CoalescePartitionsExec::execute"],
        observations=dict(scope="Один и тот же тест DataFusion на соседних коммитах. Считались живые объекты по слабым ссылкам в момент блокировки. Это не измерение общего расхода RAM.",
            columns=["Состояние", "До", "После"], rows=[
                ["Произведено пакетов за запуск"] + [str(q["produced"]) for q in df["queue"]],
                ["Осталось в памяти"] + [str(q["live"][0]) for q in df["queue"]],
                ["Пять последовательных запусков"] + [" · ".join(map(str, q["live"])) for q in df["queue"]]]),
        steps=[
            ("Выгрузить пакет на диск", "При нехватке зарезервированной памяти и разрешённой выгрузке задача записывает данные во временное хранилище.", 0, "spill_sink.push_batch(&batch)"),
            ("Отпустить пакет", "После успешной записи отправителю остаётся передать только отметку о выгрузке. Владение данными можно закончить здесь.", 0, "drop(batch);"),
            ("Дождаться места в очереди", "Ожидание теперь начинается после освобождения пакета. До правки каждая из четырёх задач всё ещё держала свой пакет.", 0, "tx.send(Ok(payload)).await")],
        discussion="https://github.com/apache/datafusion/pull/27896#discussion_r4986694933")
    red = results("storage")
    mem = "src/tree_store/page_store/page_manager.rs#TransactionalMemory::reload_for_write"
    storage = dict(slug="redb", repo="cberner/redb", pr=1449,
        base=red["versions"]["review"], head=red["versions"]["fixed"],
        title="После паники следующая запись не начиналась",
        context="Два дескриптора одной базы. Первый откатывает запись и делает новый коммит. Проверяем, может ли второй начать свою транзакцию.",
        before_root=DATA / "storage/review", after_root=DATA / "storage/fixed", original=True,
        before_entries=[mem, "src/db.rs#sync_to_peer_commit"], after_entries=[mem, "src/db.rs#sync_to_latest_commit"],
        observations=dict(scope="Публичный API redb, два дескриптора в одном процессе. Сравнение двух деревьев PR после перестройки истории. Отказ ОС и все межпроцессные чередования не проверялись.",
            columns=["Сценарий", "До", "После"], rows=[
                [{"clean":"Обычная запись", "abort":"Явная отмена", "panic":"Откат при панике", "panic-peer-commit":"Паника и промежуточный коммит второго"}[name],
                 *[{"ok":"Началась","error":"Ошибка аллокатора"}[v] for v in (a,b)]] for name,a,b in red["rows"]]),
        steps=[
            ("Сверить номер коммита", "Совпадение номера заголовка с последней устойчивой записью само по себе не гарантирует, что локальное состояние пригодно.", 0, "if header.primary_slot().transaction_id =="),
            ("Учесть незавершённое восстановление", "После отката при панике остаётся флаг. При установленном флаге пропускать перезагрузку больше нельзя.", 0, "&& !self.needs_repair()"),
            ("Загрузить состояние аллокатора", "После обновления страниц redb восстанавливает распределение памяти из сохранённого состояния.", 1, "Database::load_synced_allocator_state(mem)?")],
        discussion="https://github.com/cberner/redb/pull/1449#discussion_r3942934914")
    old, new = "a1242532fc450a5a27a0262dfefffbdb4d4457e4", "e340414fd84627ae1b918d629708b359fbd60cf2"
    root = "embedded-sdmmc/src/"
    delete = root + "volume_mgr.rs#VolumeManager::delete_entry_in_dir"
    fat = root + "fat/volume.rs#FatVolume::"
    observed = results("driver")
    observed["scope"] = "Свободные кластеры по счётчику FSInfo и по таблице FAT после каждого действия. Полная библиотека на образе FAT32 в памяти. Физическая карта и потеря питания не проверялись."
    driver = dict(slug="sd", repo="rust-embedded-community/embedded-sdmmc-rs", pr=256, base=old, head=new,
        title="Файл удалён, два кластера всё ещё заняты",
        context="Файл на 8 КБ занимает два кластера. После удаления место должно вернуться. После усечения остаётся первый кластер. Сверяем реальное размещение со счётчиком.",
        before_root=DATA / "driver" / old, after_root=DATA / "driver" / new, original=True,
        before_entries=[delete, fat + "truncate_cluster_chain"], after_entries=[delete, fat + "free_cluster_chain"],
        observations=observed, steps=[
            ("Убрать ссылку из каталога", "Сначала удаляется запись файла, чтобы она не указывала на уже переиспользуемое место.", 0, "fat.delete_directory_entry("),
            ("Пройти цепочку", "Перед очисткой каждой записи FAT драйвер запоминает следующий кластер. При удалении освобождается вся цепочка.", 1, "self.update_fat(block_cache, next, ClusterId::EMPTY)"),
            ("Обновить учёт", "Каждый освобождённый кластер увеличивает известный счётчик. При выходе за допустимое число кластеров значение становится неизвестным.", 1, ".checked_add(1)")],
        discussion="https://github.com/rust-embedded-community/embedded-sdmmc-rs/pull/256#discussion_r4238455013")
    from i3c.run import VERSIONS, source
    path="embassy-mcxa/src/i3c/target.rs"
    def tree(version):
        directory=DATA / "gallery" / VERSIONS[version][0]
        target=directory / path
        target.parent.mkdir(parents=True,exist_ok=True)
        target.write_text(source(version))
        return directory
    def pending(r):
        return [str(r[x][2])+" Б" for x in ("reviewed","final")]
    obs=results("i3c")
    assert obs["schedule_summary"]=={"total":152,"conditional_early_wait_with_queued_bytes":11}
    rows=[["Перед повторным запуском DMA",str(obs["stale_fifo_at_entry"]["reviewed_no_preflush"][2])+" Б",
           str(obs["stale_fifo_at_entry"]["final_with_preflush"][2])+" Б"]]
    for mode, title in [("normal","Штатное завершение"),("cancel_before_dma_complete","Отмена до завершения DMA")]:
        r=next(r for r in obs["rows"] if r["status"]=="ok" and r["mode"]==mode and r["seq"]==1 and r["snapshot"]==0 and r["fifo_before"]==3)
        rows.append([title]+pending(r))
    io=[path+"#I3c::dma_respond_to_read_with_ibi_scatter_gather",path+"#TxDmaGuard::drop"]
    i3c=dict(slug="i3c",repo="embassy-rs/embassy",pr=7248,base=VERSIONS["reviewed"][0],head=VERSIONS["final"][0],
        title="Когда можно очистить очередь передачи",
        context="В очереди три байта. Контроллер может дочитать их позже. Что произойдёт с остатком при отмене и перед следующей передачей?",
        before_root=tree("reviewed"),after_root=tree("final"),original=True,before_entries=io,after_entries=io,
        observations=dict(scope="Сравнение кода на момент комментария и последней ревизии закрытого PR. Исходные методы Rust запущены с моделью регистров. Порядок прерываний на плате не измерялся.",
            columns=["Остаток в FIFO","На ревью","Последняя версия"],rows=rows),
        steps=[
          ("Перед новой передачей", "Последняя версия удаляет байты старой операции перед подготовкой канала.",0,"self.flush_tx_fifo();"),
          ("Дождаться STOP", "Изменение счётчика само по себе не указывает, какая операция завершилась. В 11 из 152 модельных порядков ожидание завершилось, пока в очереди оставались байты. Это не оценка вероятности на устройстве.",0,"!= stop_seq_pre"),
          ("Сохранить или очистить", "При штатном завершении очистка отключается. При отмене флаг остаётся установленным и Drop очищает очередь.",1,"if self.flush_fifo_on_drop")],
        discussion="https://github.com/embassy-rs/embassy/pull/7248#discussion_r4260213339")
    return [join, queue, storage, driver, i3c]

def report(exe, case):
    cmd = [str(exe), "-C", str(case["after_root"]), "flow", "--before-dir", str(case["before_root"]), "--json"]
    for flag, entries in [("--entry",case["after_entries"]), ("--before-entry",case["before_entries"])]:
        for entry in entries:
            cmd.extend([flag,entry])
    data = json.loads(subprocess.check_output(cmd))
    for k in ("title","context","base","head","observations"):
        data[k] = case[k]
    study = {k:case[k] for k in ("slug","repo","pr","discussion","original")}
    data["study"] = study
    study["steps"] = []
    for title, body, index, anchor in case["steps"]:
        section = data["after"][index]
        matches = [n for n, text in enumerate(section["source"].splitlines(),section["flow"]["start"]) if anchor in text]
        if len(matches)!=1:
            raise ValueError(f"{case['slug']}: {anchor!r} at {matches}")
        study["steps"].append(dict(title=title, body=body, section=index, line=matches[0]))
    return data

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin",type=Path,default=ROOT / "target/debug/circuit")
    parser.add_argument("--deep-only", action="store_true")
    parser.add_argument("--out",type=Path,default=ROOT / "docs/demos/pull-requests.html")
    opts = parser.parse_args()
    items = deep_cases()
    if not opts.deep_only:
        from gallery_cases import cases
        items.extend(cases())
    assert len({x["slug"] for x in items}) == len(items)
    data = [report(opts.bin.resolve(), item) for item in items]
    ui = (ROOT / "apps/studio/dist/index.html").read_text()
    payload = json.dumps(dict(reading=data,offline=True,readOnly=True),ensure_ascii=False,separators=(",",":"))
    payload = payload.replace("&",r"\u0026").replace("<",r"\u003c").replace(">",r"\u003e")
    assert ui.count("<head>") == 1
    html = ui.replace("<head>",'<head><script id="circuit-data" type="application/json">'+payload+'</script>',1)
    opts.out.parent.mkdir(exist_ok=True,parents=True)
    opts.out.write_text(html)
    print(opts.out,len(items),"PR")

if __name__ == "__main__":
    main()
