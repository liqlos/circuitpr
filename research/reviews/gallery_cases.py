"""Original-source reading cases for the interactive PR gallery."""
from pathlib import Path
import hashlib
import subprocess

ROOT = Path(__file__).resolve().parents[2]
PACKETS = ROOT / ".tools/pr-lab/packets"
CACHE = ROOT / ".tools/pr-lab/gallery"


def case(slug, repo, pr, title, context, base, head, before, after, scope, rows, steps, discussion):
    original_packets = slug in {"tokio", "chrono", "ratatui", "coreutils", "itertools"}
    roots = PACKETS if original_packets else CACHE
    return {
        "slug": slug, "repo": repo, "pr": pr, "title": title, "context": context,
        "before_root": roots / base, "after_root": roots / head,
        "before_entries": before, "after_entries": after,
        "base": base, "head": head, "original": True,
        "observations": {"scope": scope, "columns": ["Сценарий", "До", "После"], "rows": rows},
        "steps": steps, "discussion": f"https://github.com/{repo}/pull/{pr}{discussion}",
    }


def entries(path, *names):
    return [f"{path}#{name}" for name in names]


def definitions():
    t = "tokio/src/runtime/scheduler/multi_thread/mod.rs"
    c = "src/duration.rs"
    r = "ratatui-core/src/terminal/"
    u = "src/uu/pr/src/pr.rs"
    i = "src/array_impl.rs"
    q = "datafusion/functions-aggregate/src/sum.rs"
    b = "widget/src/text_input.rs"
    e = "crates/ruff_notebook/src/cell.rs"
    p = "src/dynamics/solver/velocity_constraint.rs"
    pc = "src/geometry/contact_pair.rs"
    d = "embassy-stm32/src/lcd.rs"
    rat = entries(r + "resize.rs", "Terminal::resize") + entries(r + "buffers.rs", "Terminal::clear_viewport") + entries(r + "inline.rs", "compute_inline_size")
    it_before = entries(i, "CircularArrayWindows::next", "CircularArrayWindows::len", "CircularArrayWindowsInner::new", "CircularArrayWindowsInner::read_item", "CircularArrayWindowsInner::make_window")
    it_after = entries(i, "CircularArrayWindows::next", "ArrayWindowsInner::add_to_buffer", "ArrayWindowsInner::make_window")
    return [
        case("tokio", "tokio-rs/tokio", 8918,
             "Готовая задача после остановки runtime",
             "Фоновая задача вызывает панику в режиме ShutdownRuntime. После видимой остановки вызывающий поток передаёт готовую future в block_on.",
             "52b4ac7a93078a1f6de32de5150166e73876d440", "82a92331abf6e5e40d4b2b8b9f9a88d676626418",
             entries(t, "block_on_unhandled_panic@poll_fn"), entries(t, "block_on_unhandled_panic@poll_fn"),
             "Нативный Tokio, один порядок событий с уже видимой остановкой, 12 запусков на комбинацию. Гонка во время опроса future здесь не проверялась.",
             [["ShutdownRuntime · готовая future", "42", "Паника"],
              ["Future опрошена после остановки", "Да", "Нет"],
              ["Ignore · контроль", "42", "42"]],
             [("Опросить future", "Опрос начинается после проверки флага остановки.", 0, "if let std::task::Poll::Ready(v) = fut.as_mut().poll(cx) {"),
              ("Вернуть значение", "Готовое значение возвращается вызывающему потоку.", 0, "return std::task::Poll::Ready(Some(v));"),
              ("Зарегистрировать пробуждение", "Если ответа пока нет, runtime регистрирует ожидание.", 0, "match mt_handle.register_unhandled_panic_waker(cx.waker().clone()) {")],
             "#discussion_r4940333387"),
        case("chrono", "chronotope/chrono", 1337,
             "Граница наносекунд в конструкторе длительности",
             "Конструктор принимает секунды и наносекунды. Проверяем, отвергает ли он ненормализованную дробную часть.",
             "addcf663c0a6732b06516c43098b675431990ced", "ae695a412ce8682639b461b3a521579729379e4e",
             entries(c, "Duration::new"), entries(c, "Duration::new"),
             "Исходный конструктор с константами компилировался отдельно. Сравнение 121 пары не охватывает остальные методы Chrono.",
             [["Секунды 0, наносекунды 999 999 999", "Some", "Some"],
              ["Секунды 0, наносекунды 1 000 000 000", "Some", "None"],
              ["Секунды 0, наносекунды 1 000 000 001", "None", "None"]],
             [("Проверить верхнюю границу", "Сравнение отсекает наносекунды от одной секунды.", 0, "|| nanos >= 1_000_000_000"),
              ("Отклонить значение", "При выходе за диапазон конструктор возвращает None.", 0, "return None;"),
              ("Создать длительность", "После проверок возвращается исходная пара.", 0, "Some(Duration { secs, nanos: nanos as i32 })")],
             "#discussion_r1475695141"),
        case("ratatui", "ratatui/ratatui", 2485,
             "Курсор после двух изменений размера",
             "Встроенную область дважды меняют без промежуточной отрисовки. Положение курсора после первого изменения влияет на второе.",
             "cfe06d47bf49ee8af1d84a7294d7c974c18feb86", "b599254609911b51b5a187f0600968c229c613bb",
             rat, rat,
             "Штатный TestBackend, терминал 10×10, Inline(4), исходный курсор y=6. Размер меняли на 10×12 и 10×14 без draw; реальные терминалы не проверялись.",
             [["Первое изменение · область y", "5", "5"],
              ["Первое изменение · курсор y", "5", "6"],
              ["Второе изменение · область y", "5", "6"]],
             [("Вычислить смещение", "Позиция курсора задаёт положение встроенной области.", 0, "let offset_in_previous_viewport = self"),
              ("Очистить область", "Очистка может переместить курсор к началу области.", 1, ".set_cursor_position(self.viewport_area.as_position())?;"),
              ("Восстановить курсор", "После очистки курсор возвращается в вычисленную позицию.", 0, "self.backend.set_cursor_position(cursor_position)?;")],
             "#discussion_r3069885944"),
        case("coreutils", "uutils/coreutils", 17705,
             "Порядок аргументов команды pr",
             "Команда pr преобразует аргументы перед передачей в clap. Проверяем, где остаются имя файла и значения соседних опций.",
             "3e8225138fa447bc2b4c04a296bfc3f8fccbf27e", "348f7202b90c7a65d52e9f011061460dea794b2e",
             entries(u, "recreate_arguments"), entries(u, "recreate_arguments"),
             "Вызвана исходная функция с сокращённой конфигурацией clap для выбранных опций. Сравнивается преобразованный список, вывод pr и файловая система не проверялись.",
             [["-n=3 -n file.txt", "-n =3 5 -n file.txt", "-n =3 -n 5 file.txt"],
              ["-n file.txt", "-n 5 file.txt", "-n 5 file.txt"],
              ["-t -- -n=3", "-t -- -n =3", "-t -- -n=3"]],
             [("Остановить разбор", "После двойного дефиса остальные аргументы передаются без изменений.", 0, 'arguments.extend(args[index + 1..].iter().cloned());'),
              ("Разделить опцию", "Форма -n=3 раскладывается на опцию и значение.", 0, 's.strip_prefix("-n=")'),
              ("Добавить ширину", "Для -n без ширины подставляется значение по умолчанию.", 0, "arguments.push(NumberingMode::default().width.to_string().into());")],
             "#discussion_r5008000652"),
        case("itertools", "rust-itertools/itertools", 1086,
             "Остаток циклических окон после шага",
             "Итератор выдаёт циклические окна для конечной последовательности. После первого окна сравниваем заявленную длину с числом оставшихся окон.",
             "8e4550c5192013651a7b1852bccb5ba932ceebf1", "6038583b774d8ee4f88872e7806d2d9b7789f01f",
             it_before, it_after,
             "Исходные определения скомпилированы с минимальным окружением, проверены длины 0–6 и ширины 1–6. После правки доступен size_hint, точная длина через этот интерфейс не обещается.",
             [["[0,1,2], ширина 2 · окон осталось", "2", "2"],
              ["[0,1,2], ширина 2 · подсказка длины", "1", "(0, None)"],
              ["[0,1,2], ширина 2 · окна", "[0,1], [1,2], [2,0]", "[0,1], [1,2], [2,0]"]],
             [("Создать первое окно", "При первом вызове сохраняется состояние итератора.", 0, "let inner = CircularArrayWindowsInner {"),
              ("Проверить завершение", "Счётчик префикса определяет конец циклического обхода.", 0, "if N == 0 || inner.prefix_pos + 1 == N {"),
              ("Прочитать следующий элемент", "Прочитанный элемент добавляется в буфер окна.", 1, "self.window[self.window_start] = item;")],
             "#discussion_r2809014983"),
        case("datafusion", "apache/datafusion", 28780,
             "Отрицательный ноль при подстановке SUM",
             "Планировщик пытается заменить SUM литералом по статистике столбца. Если статистики недостаточно, вычисление должно остаться исполнителю.",
             "9ebc2891e8028b2ec99147628027cefe7c73abbe", "e8a83fa47e19757525c58cc33c02bd9b6f77ab2c",
             entries(q, "Sum::value_from_stats"), entries(q, "Sum::value_from_stats"),
             "Метод исполнен с адаптерами Int64 и Float64, включая побитовое сравнение значений. Проверено 278 допустимых комбинаций; весь планировщик и поставщик статистики не запускались.",
             [["Точная сумма +0.0, счётчики неизвестны", "Отказ", "Отказ"],
              ["Точная сумма −0.0, счётчики неизвестны", "Литерал −0.0", "Отказ"],
              ["Точная сумма −0.0, строк 3, NULL 3", "NULL", "NULL"]],
             [("Оценить наличие значений", "Число строк и NULL помогает определить наличие данных.", 0, "let has_values = match (statistics_args.statistics.num_rows, col_stats.null_count)"),
              ("Сравнить сумму с нулём", "При неизвестных счётчиках нулевую сумму нормализуют перед сравнением.", 0, ".is_ok_and(|zero| zero == val.clone().normalize())"),
              ("Проверить тип приведения", "Для выражения CAST проверяются тип результата и тип значения.", 0, "if let Some(cast_type) = cast_type {")],
             "#discussion_r5062296089"),
        case("iced", "iced-rs/iced", 2793,
             "Позиция ввода при выделении текста",
             "Виджет перерисовывается при активном окне. Сравниваем запросы позиции метода ввода для курсора и выделения.",
             "7979125ed793918dd4a0e5a1ddec8d17bffbd5bf", "f62529747570144eb3e4822dde514d46a65b86ee",
             entries(b, "TextInput::update"), entries(b, "TextInput::update"),
             "Исходная ветка перерисовки вызвана через адаптеры курсора, фокуса и оболочки. Реальная оконная система и положение окна IME не проверялись.",
             [["Окно активно · курсор 2", "IME=2, мигание да", "IME=2, мигание да"],
              ["Окно активно · выделение 1…4", "Нет запроса IME", "IME=1, мигание нет"],
              ["Окно неактивно · выделение", "Нет запроса IME", "Нет запроса IME"]],
             [("Получить событие", "Ветка обрабатывает запрос перерисовки окна.", 0, "Event::Window(window::Event::RedrawRequested(now)) => {"),
              ("Проверить фокус", "Обновление выполняется для активного окна.", 0, "if focus.is_window_focused {"),
              ("Передать позицию IME", "При фокусе запрос выполняется и для выделенного текста.", 0, "shell.request_input_method(&self.input_method(")],
             "#discussion_r1953473792"),
        case("ruff", "astral-sh/ruff", 32041,
             "Пустая строка перед командой IPython",
             "Ruff определяет, требует ли ячейка Jupyter обработки команд IPython. Перед командой в ячейке могут быть пустые строки.",
             "46bff5f945dcf38512c5f75f9a01b37de29d40ed", "e54f9c6844d16d3f2edbbede53f4c3d7c44553eb",
             entries(e, "Cell::is_magic_cell"), entries(e, "Cell::is_magic_cell"),
             "Исходный метод с простым адаптером строк LF проверен на восьми входах. Чтение JSON и полный анализатор Ruff не запускались.",
             [["Пустая строка, затем pip install requests", "false", "true"],
              ["pip install requests", "true", "true"],
              ["x = 1, затем %%bash", "false", "false"]],
             [("Подготовить строки", "Метод рассматривает строки содержимого ячейки.", 0, "let mut lines = lines"),
              ("Пропустить пустые строки", "Проверка убирает пустые строки перед первым содержимым.", 0, ".skip_while(|line| line.trim().is_empty())"),
              ("Проверить начало ячейки", "Первый содержательный фрагмент проверяется на команды IPython.", 0, "if let Some(line) = lines.peek() {")],
             "#discussion_r5000164359"),
        case("rapier", "dimforge/rapier", 114,
             "Отскок и расстояние между телами",
             "Решатель контактов вычисляет правую часть нормального ограничения. При отскоке учитываются скорость, восстановление и расстояние.",
             "f79dcf981e69c70910708839e448d86b003d1d11", "5e7eedc3fdf74b49ecd999b003570bf352ee3f11",
             entries(p, "VelocityConstraint::generate") + entries(pc, "SolverContact::is_bouncy"),
             entries(p, "VelocityConstraint::generate") + entries(pc, "SolverContact::is_bouncy"),
             "Исходные выражения исполнены с адаптерами контакта и двумерных векторов f32. Из 120 сочетаний 30 различались; полный решатель и достижимость всех состояний не проверялись.",
             [["Скорость −4, расстояние 0.125, восстановление 0.5, inv_dt=8", "−6", "−5"],
              ["Тот же отскок, расстояние 0", "−6", "−6"],
              ["Скорость −4, расстояние 0.125, восстановление 0, inv_dt=8", "−3", "−3"]],
             [("Определить отскок", "Признак контакта зависит от импульса и коэффициента восстановления.", 0, "let is_bouncy = manifold_point.is_bouncy() as u32 as Real;"),
              ("Учесть скорость", "Вклад относительной скорости масштабируется восстановлением.", 0, "let rhs = (1.0 + is_bouncy * manifold_point.restitution)"),
              ("Добавить расстояние", "Положительное расстояние входит в правую часть.", 0, "+ manifold_point.dist.max(0.0) * inv_dt;")],
             "#discussion_r578411687"),
        case("embassy", "embassy-rs/embassy", 7287,
             "Выбор частоты кадров для LCD",
             "Драйвер LCD подбирает делители для заданной частоты кадров. Сравниваем вычисленную частоту с доступными вариантами.",
             "2d2e026e2fb8f51498b19e7f06ae4f566a4e244e", "c88895b6bb1bedf7294f71fbbc8a7c0238a843f7",
             entries(d, "Lcd::new", "previous_power_of_two"), entries(d, "Lcd::new"),
             "Исходный расчёт делителей исполнен отдельно от оборудования. Перебраны 225 сочетаний при такте 32 768 Гц, целях 20–64 и пяти duty; реальные режимы LCD не проверялись.",
             [["Цель 20, duty 1 · частота", "1092", "20"],
              ["Цель 20, duty 2 · частота", "20", "20"],
              ["Цель 41, duty 1 · частота", "1092", "42"]],
             [("Вычислить деление", "Целевая частота переводится в отношение к входному такту.", 0, "let target_division = lcd_clk.0 / target_clock;"),
              ("Выбрать степень двойки", "Для кандидата вычисляется целый двоичный логарифм.", 0, "let Some(trial_ps) = (target_division / (trial_div + 16)).checked_ilog2() else {"),
              ("Проверить частоту", "Кандидаты ниже целевой частоты пропускаются.", 0, "if fps < config.target_fps.0 {")],
             "#discussion_r4318199214"),
    ]


def local_source(slug, version, path):
    sha = version
    if slug == "datafusion":
        return ROOT / "research/reviews/query/sources" / ("review.rs" if sha.startswith("9ebc") else "fixed.rs")
    if slug == "iced":
        return ROOT / f".tools/pr-lab/browser/{sha}.rs"
    if slug == "ruff":
        return ROOT / f".tools/pr-lab/editor/{sha}.cell.rs"
    if slug == "rapier":
        return ROOT / (".tools/pr-lab/engine/" + sha + "-" + path.replace("/", "_"))
    if slug == "embassy":
        return ROOT / f".tools/pr-lab/device/lcd-{sha}.rs"
    return None


def materialize(c):
    for root, sha, targets in [(c["before_root"], c["base"], c["before_entries"]),
                               (c["after_root"], c["head"], c["after_entries"])]:
        for target in targets:
            path, _ = target.split("#", 1)
            dest = root / path
            if dest.exists():
                continue
            source = local_source(c["slug"], sha, path)
            if source is not None and source.exists():
                data = source.read_bytes()
            else:
                data = subprocess.check_output(["gh", "api", f"repos/{c['repo']}/contents/{path}?ref={sha}",
                                                "-H", "Accept: application/vnd.github.raw+json"])
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)


def cases():
    result = definitions()
    for c in result:
        materialize(c)
    return result


if __name__ == "__main__":
    for c in cases():
        print(c["slug"], c["before_root"], c["after_root"])
