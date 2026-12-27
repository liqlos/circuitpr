"""Replay checks on pinned Rust sources. --ratatui additionally builds a trusted library offline."""
import argparse
import io
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess as sp
import tarfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PAIRS = {it["number"]: it for it in json.loads((HERE / "pairs.json").read_text())}
RTC = "embassy-stm32/src/rtc/mod.rs"
CAN = "embassy-mcxa/src/flexcan/classic/asynchronous.rs"
CACHE = "embassy-usb/src/class/msc/device/block_device.rs"
TOKIO = "tokio/src/runtime/io/driver/uring.rs"


def command(*args, cwd=None):
    return sp.check_output(args, cwd=cwd, text=True)


def blob(number, path, side, reviewed=None):
    item = PAIRS[number]
    row = next(f for f in item["files"] if f["path"] == path)
    oid = row["before" if side == "base" else "after"]["oid"]
    repo = ROOT / item["local"]["folder"]
    obj = item["local"][side] + ":" + path
    assert command("git", "rev-parse", obj, cwd=repo).strip() == oid
    if reviewed and reviewed != oid:
        raise ValueError("Only the reviewed excerpts may be compiled")
    return command("git", "cat-file", "blob", oid, cwd=repo)


def circuit(root, *args, expect=0):
    run = sp.run([BIN, "-C", root, *args], text=True, capture_output=True)
    if run.returncode != expect:
        raise RuntimeError(f"{args} → {run.returncode}\n{run.stderr}\n{run.stdout[:650]}")
    return json.loads(run.stdout) if run.stdout.startswith("{") else run.stdout


def one_file(tmp, number, path, title, context):
    root = tmp / str(number)
    target = root / path
    target.parent.mkdir(parents=True)
    command("git", "init", "-q", cwd=root)
    for side in ("base", "head"):
        target.write_text(blob(number, path, side))
        command("git", "add", "--", path, cwd=root)
        command("git", "-c", "user.name=Local", "-c", "user.email=local@example.invalid",
                "-c", "commit.gpgSign=false", "commit", "-qm", side, cwd=root)
    report = circuit(root, "review", "--base", "HEAD~1", "--head", "HEAD",
                     "--title", title, "--context", context, "--json")
    item = PAIRS[number]
    # Both trees here contain just one verified blob. Source links refer to
    # the corresponding blob in the upstream revision, never the scratch git.
    report.update(base=item["source"]["merge_base"], head=item["source"]["head"],
                  pr=item["url"], scope="Сравнение одного файла. Весь PR не проверялся.",
                  study=dict(slug=str(number), repo=item["repo"], pr=number,
                             discussion=item["url"], original=True, steps=[]))
    return report


def arithmetic(tmp):
    report = one_file(tmp, 7248, RTC, "Как изменилось представление времени",
                      "Сравниваются выходы функции RTC до записи в регистры. Действие масок регистров здесь не установлено.")
    change = next(c for c in report["checks"] if c["function"] == "byte_to_bcd2")
    fragment = change["fragment"]
    assert change["status"] == "open" and fragment["summarized_loop"] and fragment["status"] == "refuted"

    def body(side, oid):
        src = blob(7248, RTC, side, oid)
        start = src.index("pub(crate) fn byte_to_bcd2(")
        return src[start:src.index("\n}", start) + 2]

    a = body("base", "bb0b899caf7c019e8eab5d54dbbc2970549d3ddb")
    b = body("head", "d7ac3cc94dd7ec137224b1185ef3be81c78023af")
    harness = tmp / "rtc.rs"
    harness.write_text("mod old {\n" + a + "\n}\nmod new {\n" + b + "\n}\n" + """
fn main() {
    for x in u8::MIN..=u8::MAX {
        let (a,b) = old::byte_to_bcd2(x);
        let (c,d) = new::byte_to_bcd2(x);
        println!("{x} {a} {b} {c} {d}");
    }
}
""")
    predicted = [x for region in fragment["ranges"] for x in range(region["start"], region["end"] + 1)]
    case = fragment["example"]
    operand = case["inputs"]["byte"]["u8"]
    for level, checks in [(0, "on"), (3, "off")]:
        exe = tmp / "rtc"
        command("rustc", "--edition=2024", "-C", f"opt-level={level}", "-C", f"overflow-checks={checks}",
                harness, "-o", exe)
        rows = [list(map(int, line.split())) for line in command(exe).splitlines()]
        assert [r[0] for r in rows] == list(range(256))
        observed = [x for x, a, b, c, d in rows if (a, b) != (c, d)]
        assert predicted == observed
        for side, actual in [("left", rows[operand][1:3]), ("right", rows[operand][3:])]:
            assert actual == [v["u8"] for v in case[side]["outcome"]["values"]]
        print("RTC", checks, len(observed), "/ 256", fragment["ranges"], "example", rows[operand])
    return report


def reorder(tmp):
    report = one_file(tmp, 8566, TOKIO, "Когда вызывается wake_by_ref",
                      "Обход очереди завершений. Проверьте, что успевает произойти к моменту пробуждения задачи.")
    change = next(c for c in report["checks"] if c["function"] == "UringContext::dispatch_completions")
    diff = change["trace"]["reordered"][0]
    calls = ["waker.wake_by_ref()", "Lifecycle::Completed(cqe)"]
    assert [c["text"] for c in diff["before"]] == calls
    assert [c["text"] for c in diff["after"]] == calls[::-1]
    for key, rev in [("before", "base"), ("after", "head")]:
        lines = blob(8566, TOKIO, rev).splitlines()
        assert all(c["text"] in lines[c["line"] - 1] for c in diff[key])
    print("Tokio", diff)
    return report


def can(tmp):
    rust = blob(7248, CAN, "head", "abd0c4d31943d1e520f359fec87f3150958f9306")
    start = rust.index("/// Stores information tracking how many RX messages")
    excerpt = rust[start:rust.index("/// Functions for `FlexCanTx` that are specific to `Async` mode.", start)]
    root = tmp / "can"
    src = root / "src/lib.rs"
    src.parent.mkdir(parents=True)
    code = "pub mod flexcan { pub mod classic { pub mod asynchronous {\n" + excerpt + "}}}\n"
    src.write_text(code)
    (root / "Cargo.toml").write_text('[package]\nname="can-excerpt"\nversion="0.1.0"\nedition="2024"\n[workspace]\n')
    command("cargo", "generate-lockfile", "--offline", cwd=root)
    name = "flexcan::classic::asynchronous::RxDroppedCount::total"
    fields = ["self.software_channel", "self.hardware_fifo"]
    rule = dict(id=name, kind="pure", inputs=[dict(id=x, type="u32") for x in fields],
                outputs=[dict(id="total", type="u32")], bindings=[dict(id="total", op="add_exact", args=fields)],
                results=[{"ref": "total"}], implementation=dict(mode="bound", symbol=name, file="src/lib.rs"))
    (root / "circuit.json").write_text(json.dumps(dict(format=6, entry=name, nodes=[rule])))
    def check(status, *flags):
        result = circuit(root, "verify", "--json", "--strict", *flags, expect={"proved": 0, "refuted": 1, "open": 3}[status])
        assert result["checks"][0]["status"] == status
        return result["checks"][0]
    check("open")
    check("proved", "--mir", "--overflow", "checked")
    src.write_text(code.replace("self.software_channel + self.hardware_fifo", "self.software_channel - self.hardware_fifo"))
    result = check("refuted", "--mir", "--overflow", "checked")
    assert result["example"]["differs"]
    print("CAN source open · checked MIR proved · injected subtraction refuted", result["example"]["inputs"])


def write_back(tmp, out):
    root = tmp / "usb"
    path = root / CACHE
    path.parent.mkdir(parents=True)
    original = blob(7223, CACHE, "head")
    path.write_text(original)
    entry = "SectorCache::write_back"
    load = "SectorCache::load"
    spec = circuit(root, "lift", "--trace", "--entry", CACHE + "#" + entry, "--entry", CACHE + "#" + load)
    # Write the required control order independently of the implementation.
    # The separate load graph remains an extracted reference for regression.
    states = [
        dict(kind="test", text="let (true, Some(lba)) = (self.dirty, self.lba)", next={"yes": 1, "no": 6}),
        dict(kind="action", text="self.device.write_blocks(lba, self.buf)", next={"next": 2}),
        dict(kind="await", text="await", next={"pending": 2, "ready": 3}),
        dict(kind="try", text="?", next={"continue": 4, "residual": 5}),
        dict(kind="write", text="self.dirty = false", next={"next": 6}),
        dict(kind="return", text="FromResidual"),
        dict(kind="return", text="Ok(())"),
    ]
    spec["nodes"][0]["behavior"] = {"states": states}
    spec["nodes"][0]["note"] = "Embassy #7223 · отдельно задан порядок записи. Выберите исходы, чтобы проследить путь."
    spec["nodes"][1]["note"] = "Embassy #7223 · эталон для этого метода извлечён из того же исходника."
    contract = root / "circuit.json"
    contract.write_text(json.dumps(spec))
    def verify(exit_code, expected, file=None, method=entry):
        args = ["verify", "--json", "--strict"]
        if file and out:
            args += ["--html", str(root / file)]
        result = circuit(root, *args, expect=exit_code)
        checks = {x["node"]: x for x in result["checks"]}
        assert checks[method]["status"] == expected and checks[method]["method"] == "source-trace"
        if file and out:
            (out / file).write_bytes((root / file).read_bytes())
        return checks[method]["evidence"]
    verify(0, "proved", "write-back.html")
    for choices, stores in [(["no"], 0), (["yes", "pending", "ready", "residual"], 0), (["yes", "ready", "continue"], 1)]:
        result = circuit(root, "run", "--entry", entry, "--inputs", json.dumps(choices))
        for key in ("code", "schema"):
            assert result[key]["complete"] and sum(s["kind"] == "write" for s in result[key]["steps"]) == stores
    call = "self.device.write_blocks(lba, self.buf).await?;"
    dirty = "self.dirty = false;"
    saved = call + "\n            " + dirty
    assert original.count(saved) == 1
    path.write_text(original.replace(saved, dirty + "\n            " + call))
    assert verify(1, "refuted")["after"]["kind"] == "write"
    path.write_text(original.replace(saved, "let status = " + call.replace("?", "") + "\n            " + dirty + "\n            status?;"))
    assert verify(1, "refuted")["after"]["kind"] == "bind"
    path.write_text(original.replace(call, "unknown!(); " + call))
    verify(3, "open")
    path.write_text(original.replace("self.lba = None;", "self.lba = Some(device_lba);"))
    verify(1, "refuted", method=load)
    path.write_text(original.replace(call, call.replace("?", "")))
    spec["nodes"][0]["note"] = "Контрольная правка в копии Embassy #7223. В исходном PR этого расхождения нет."
    contract.write_text(json.dumps(spec))
    delta = verify(1, "refuted", "write-back-change.html")
    assert delta["before"]["kind"] == "try" and delta["after"]["kind"] == "write"
    print("USB manual action contract proved · 3 paths checked · 4 injected changes refuted · unknown macro open")


QUEUE = "embassy-stm32/src/usb/double_buffer.rs"


def queue_rules(checked):
    def op(name, *args):
        return dict(op=name, args=list(args))

    def u(n):
        return {"u8":n}

    def choose(c, a, b):
        return op("if", c, a, b)

    def both(a,b):
        return op("and",a,b)

    def flip(v):
        return op("bitxor",v,u(1))

    no = {"bool":False}
    nodes, examples = [], []
    terms = {"panicked":"Паника", "result":"Выдать буфер", "next.queued":"Пакетов после",
             "next.next":"Следующий буфер", "self.queued":"Пакетов до", "self.next":"Свободный буфер",
             "self.ready":"Готово до", "self.head":"Первый буфер", "self.armed":"Приём разрешён",
             "next.ready":"Готово после", "next.head":"Первый после", "next.armed":"Приём после"}

    def add(method, title, values, *, index=False):
        tx = method.startswith("Tx")
        fields = ["queued","next"] if tx else ["ready","head","armed"]
        name = "queue::"+method
        terms[name+"#step"] = "Пример"
        ports = [dict(id=f,type="bool" if f=="armed" else "u8") for f in fields]
        ins = [dict(p,id="self."+p["id"]) for p in ports]
        if index:
            outs = [dict(id="variant.is_some",type="bool"),dict(id="variant.some_usize",type="u64")]
        else:
            outs = [dict(id="panicked",type="bool"),dict(id="result",type="bool"),
                    *(dict(p,id="next."+p["id"]) for p in ports)]
        bindings = [dict(id="v"+str(i), **(v if "op" in v else op("identity",v))) for i,v in enumerate(values)]
        assert len(outs)==len(bindings)
        for binding, port in zip(bindings,outs):
            terms[name+"#"+binding["id"]] = terms[port["id"]]
        nodes.append(dict(id=name,label=title,kind="pure",inputs=ins,outputs=outs,bindings=bindings,
                          results=[{"ref":b["id"]} for b in bindings],
                          implementation=dict(mode="bound",symbol=name,file="src/queue.rs")))
        cases = [(0,0),(1,1),(2,0),(255,1)] if tx else [
            (0,0,True),(1,1,True),(2,0,False),(1,0,False),(0,1,False),(255,1,True)]
        examples.append(dict(node=name,name=title,rows=[
            {p["id"]:{p["type"]:v} for p,v in zip(ins,row,strict=True)} for row in cases]))

    q, n = "self.queued","self.next"
    add("TxQueue::enqueue","Передача · добавить пакет",[
        op("ge",q,u(2)),op("eq",q,u(0)),
        choose("v0",q,op("add_exact",q,u(1))),choose("v0",n,flip(n))])
    nodes[-1]["observe"] = {"Ответ с учётом паники":op("tuple","panicked","result")}
    add("TxQueue::complete","Передача · завершить",[
        no,op("gt",q,u(1)),op("sub_saturating",q,u(1)),n])
    r,h,a = "self.ready","self.head","self.armed"
    idle = op("not",a)
    add("RxQueue::arm_if_free","Приём · разрешить",[
        no,both(idle,op("lt",r,u(2))),r,h,op("or",a,"v1")])
    overflow = both(a,op("eq",r,u(255))) if checked else no
    wrap = op("eq",r,u(255)) if not checked else no
    add("RxQueue::complete","Приём · завершить",[
        overflow,both(a,op("or",op("eq",r,u(0)),wrap)),
        choose(op("or",idle,"v0"),r,op("add_wrapping",r,u(1))),h,"v1"])
    add("RxQueue::consume","Приём · прочитать",[
        op("eq",r,u(0)),both(idle,both(op("gt",r,u(0)),op("le",r,u(2)))),
        op("sub_saturating",r,u(1)),choose("v0",h,flip(h)),op("or",a,"v1")])
    terms.update({"variant.is_some":"Есть буфер","variant.some_usize":"Номер буфера"})
    add("TxQueue::free_buffer","Передача · свободный буфер",[
        op("lt",q,u(2)), choose("v0",op("cast:u64",n),{"u64":"0"})],index=True)
    add("RxQueue::next_packet","Приём · готовый пакет",[
        op("gt",r,u(0)), choose("v0",op("cast:u64",h),{"u64":"0"})],index=True)
    return dict(format=6,entry=nodes[0]["id"],nodes=nodes,scenarios=examples,terms=terms)


def double_buffer(tmp, out):
    source = blob(7248, QUEUE, "head", "8811203b68430dd41887432a0f6f4d427ddc553c")
    root = tmp / "queue"
    (root / "src").mkdir(parents=True)
    (root / "Cargo.toml").write_text('[package]\nname="queue"\nversion="0.1.0"\nedition="2024"\n[workspace]\n')
    module = root / "src/queue.rs"
    lib = root / "src/lib.rs"
    spec = root / "circuit.json"
    lib.write_text("#![allow(dead_code, unexpected_cfgs)]\nmod queue;\n")
    module.write_text(source)
    command("cargo","generate-lockfile","--offline",cwd=root)
    command("rustc","--edition=2024","--test","src/lib.rs","-o","queue-tests",cwd=root)
    print("USB source tests",command(root / "queue-tests",cwd=root).strip().splitlines()[-1])
    args = ["verify","--mir","--package","queue","--strict","--json"]
    profiles = [["--overflow","checked"],["--release","--overflow","wrapping"]]
    for flags in profiles:
        spec.write_text(json.dumps(queue_rules("checked" in flags),ensure_ascii=False))
        report = circuit(root,*args,*flags)
        assert len(report["checks"])==7 and all(c["status"]=="proved" for c in report["checks"])
        assert sum(c["method"]=="rustc-mir-state" for c in report["checks"])==5
    print("USB unmodified module · 5 transitions and 2 optional buffer indices match in both builds")

    def explore(owner, flags, expect=0):
        prefix = "queue::"+owner+"::"
        op = "enqueue" if owner=="TxQueue" else "consume"
        calls = ["explore","--from",prefix+"new","--step",prefix+op,"--step",prefix+"complete",*flags]
        raw = circuit(root,*calls,"--concrete",expect=expect)["check"]
        data = circuit(root,*calls,expect=expect)["check"]
        assert data["status"]==raw["status"] and data["evidence"]["path"]==raw["evidence"]["path"]
        if not expect:
            for c, count in ((raw,6),(data,3)):
                e = c["evidence"]
                assert c["status"]=="proved" and (e["states"],e["transitions"],e["panics"])==(count,count*2,count//3)
            assert data["evidence"]["omitted_from_key"]==["self.next" if owner=="TxQueue" else "self.head"]
        return data

    # Keep the checked rules fixed across both builds. The wrapping profile
    # differs for armed queues at 255 packets, but can this occur from new()?
    spec.write_text(json.dumps(queue_rules(True),ensure_ascii=False))
    different = circuit(root,*args,*profiles[1],expect=1)
    mismatch, = [c for c in different["checks"] if c["status"]!="proved"]
    assert mismatch["status"]=="refuted" and mismatch["node"]=="queue::RxQueue::complete"
    inputs = mismatch["example"]["inputs"]
    assert inputs["self.ready"]=={"u8":255} and inputs["self.armed"]=={"bool":True}
    for flags in profiles:
        for owner in ("TxQueue","RxQueue"):
            explore(owner,flags)
    print("USB checked rules vs wrapping · refuted on ready=255, armed=true · both builds match from new · 6 states → 3 classes per queue")

    # The external native caller needs access to private fields. Check the
    # visibility-only copy against the same independent rules before mutating it.
    public = source.replace("pub(super)","pub").replace("    fn arm_if_free","    pub fn arm_if_free")
    for field in ["queued","next","ready","head","armed"]:
        assert public.count("\n    "+field+":")==1
        public = public.replace("\n    "+field+":","\n    pub "+field+":")
    lib.write_text(lib.read_text().replace("mod queue;","pub mod queue;"))
    module.write_text(public)
    for flags in profiles:
        checked = "checked" in flags
        spec.write_text(json.dumps(queue_rules(checked),ensure_ascii=False))
        report = circuit(root,*args,*flags,"--native")
        rows = [o for c in report["checks"] for o in c["native"]["observations"]]
        assert len(rows)==36 and all(o["differs"] is False for o in rows)
        free = next(c for c in report["checks"] if c["node"].endswith("TxQueue::free_buffer"))
        assert [r["actual"]["values"] for r in free["native"]["observations"]]==[
            [{"bool":present},{"u64":value}] for present,value in [(True,"0"),(True,"1"),(False,"0"),(False,"0")]]
        complete = next(c for c in report["checks"] if c["node"].endswith("RxQueue::complete"))
        values = complete["native"]["observations"][-1]["actual"]["values"]
        assert [next(iter(v.values())) for v in values] == [checked,not checked,255 if checked else 0,1,not checked]
        print("USB public copy",flags,len(rows),"native observations · overflow case",values)

    spec.write_text(json.dumps(queue_rules(True),ensure_ascii=False))
    cross = circuit(root,*args,*profiles[1],"--native",expect=1)
    changed, = [c for c in cross["checks"] if c["status"]!="proved"]
    assert changed["node"]==mismatch["node"] and changed["status"]=="refuted"
    assert any(o["inputs"]==changed["example"]["inputs"] and o["differs"] is True
               for o in changed["native"]["observations"])

    assert public.count("self.next ^= 1;")==1
    module.write_text(public.replace("self.next ^= 1;", "self.next ^= 0;"))
    model = queue_rules(True)
    model["nodes"][0]["note"] = ("В копии USB-очереди Embassy отключили переключение буфера. Уже с первого пакета "
                               "номер следующего буфера расходится со схемой. В исходном PR такой правки нет.")
    spec.write_text(json.dumps(model,ensure_ascii=False))
    html = ["--html",str(root/"buffer.html")] if out else []
    report = circuit(root,*args,*profiles[0],"--native",*html,expect=1)
    changed, = [c for c in report["checks"] if c["status"]!="proved"]
    assert changed["node"]==model["entry"] and changed["status"]=="refuted"
    assert changed["observables"][0]["status"]=="proved"
    case = next(o for o in changed["native"]["observations"] if o["inputs"]==model["scenarios"][0]["rows"][0])
    x,y = [case[side]["values"] for side in ["expected","actual"]]
    assert x[:3]==y[:3]==[{"bool":False},{"bool":True},{"u8":1}]
    assert x[3]=={"u8":1} and y[3]=={"u8":0}
    reachable = explore("TxQueue",profiles[0],expect=1)
    assert reachable["evidence"]["path"]==[model["entry"]] and reachable["example"]["inputs"]==case["inputs"]
    print("USB injected missing toggle · answer and panic equal · next state refuted · shortest trace new → enqueue")
    if out:
        (out/"buffer.html").write_bytes((root/"buffer.html").read_bytes())


def checked_exit(tmp, statement, *, signed):
    # Preserve the original statement, exposing just its inputs and the
    # successful value. Neither caller nor the surrounding iterator is compiled.
    name = "upper" if signed else "place"
    root = tmp / name
    (root / "src").mkdir(parents=True)
    (root / "Cargo.toml").write_text(f'[package]\nname="{name}"\nversion="0.1.0"\nedition="2024"\n[workspace]\n')
    x,y = ("value","step") if signed else ("remaining_width","width")
    ty = "i64" if signed else "u16"
    body = statement.strip()
    if body != ("let upper = value.checked_add(step)?;" if signed else "remaining_width = remaining_width.checked_sub(width)?;"):
        raise ValueError("Unexpected checked expression")
    var = "" if signed else "mut "
    result = "upper" if signed else x
    (root / "src/lib.rs").write_text(f"pub fn {name}({var}{x}:{ty},{y}:{ty})->Option<{ty}> {{\n{body}\nSome({result})\n}}\n")
    command("cargo","generate-lockfile","--offline",cwd=root)
    def op(kind,*args):
        return dict(op=kind,args=list(args))
    def integer(v):
        return {ty:str(v) if signed else v}
    if signed:
        # A step of either sign must move in its own direction.
        value = op("add_wrapping",x,y)
        present = op("if",op("lt",y,integer(0)),op("le","v",x),op("ge","v",x))
        cases = [(0,0),(1,-1),(1,2),(-1,-2),(2**63-1,1),(-2**63,-1),(-2**63,2**63-1)]
    else:
        value = op("sub_saturating",x,y)
        present = op("le",y,x)
        cases = [(0,0),(0,1),(2,1),(2,2),(2,3),(65535,65535),(65535,0)]
    node = dict(id=name,kind="pure",inputs=[dict(id=k,type=ty) for k in (x,y)],
                outputs=[dict(id="variant.is_some",type="bool"),dict(id="variant.some",type=ty)],
                bindings=[dict(id="v",**value),dict(id="valid",**present),
                          dict(id="payload",**op("if","valid","v",integer(0)))],
                results=[{"ref":"valid"},{"ref":"payload"}],
                implementation=dict(mode="bound",symbol=name,file="src/lib.rs"))
    scenario = dict(name=name,node=name,rows=[{x:integer(a),y:integer(b)} for a,b in cases])
    (root/"circuit.json").write_text(json.dumps(dict(format=6,entry=name,nodes=[node],scenarios=[scenario])))
    for flags in [[],["--release"]]:
        r = circuit(root,"verify","--mir","--native","--strict","--json",*flags)
        check, = r["checks"]
        rows = check["native"]["observations"]
        assert check["status"]=="proved" and len(rows)==len(cases)
        for (a,b),row in zip(cases,rows,strict=True):
            answer = a+b if signed else a-b
            fits = -2**63<=answer<2**63 if signed else answer>=0
            assert row["differs"] is False and row["actual"]["values"]==[{"bool":fits},integer(answer if fits else 0)]
        print("checked exit", name, r["compiled"]["target"], flags, len(rows), "native observations")


def compare_profiles(tmp):
    root = tmp / "choices"
    (root / "src").mkdir(parents=True)
    (root / "Cargo.toml").write_text('[package]\nname="choices"\nversion="0.1.0"\nedition="2024"\n[workspace]\n')
    body = ["pub fn choices(x:u32,flags:u32)->Option<u32>{ let mut v=x;"]
    for bit in range(32):
        body.append(f"let t{bit}=if flags & {1<<bit} == 0 {{v.checked_sub(1)}} else {{v.checked_add(1)}}; v=t{bit}?;")
    (root / "src/lib.rs").write_text("\n".join([*body,"Some(v)}"]))
    command("cargo","generate-lockfile","--offline",cwd=root)
    spec = circuit(root,"lift","--mir","--entry","choices")
    (root / "circuit.json").write_text(json.dumps(spec))
    report = circuit(root,"verify","--mir","--release","--strict","--json")
    check, = report["checks"]
    assert check["status"]=="proved"
    proof = check["proof"]
    script = proof["smt"].split("(get-value")[0]
    assert sp.check_output([os.environ["CIRCUIT_Z3"],"-in","-smt2"],input=script,text=True).strip()=="unsat"
    print("synthetic 32 choices · dev to release",len(spec["nodes"][0]["bindings"]),"bindings",
          proof["reason"],report["elapsed_ms"],"ms · replayed unsat")


def rect_rules(*, saturate_margin=True):
    prefix = "ratatui_core::layout::rect::Rect::"
    x, y, w, h = keys = ["self.x", "self.y", "self.width", "self.height"]
    def op(name, *args):
        return dict(op=name, args=list(args))
    def u32(x):
        return op("cast:u32", x)

    def empty(x):
        return op("eq", x, {"u16": 0})

    def clamped(a, b):
        return op("cast:u16", op("min", op("add_exact", u32(a), u32(b)), {"u32": 65535}))
    rules = {
        "right": ("u16", clamped(w, x)),
        "area": ("u32", op("mul_exact", u32(h), u32(w))),
        "is_empty": ("bool", op("or", empty(h), empty(w))),
        "bottom": ("u16", clamped(h, y)),
        "left": ("u16", op("identity", x)),
        "top": ("u16", op("identity", y)),
    }
    labels = dict(area="Площадь", is_empty="Пустой прямоугольник", right="Правая граница",
                  bottom="Нижняя граница", left="Левая граница", top="Верхняя граница")
    nodes = []
    for k, (ty, expression) in rules.items():
        name = prefix + k
        node = dict(id=name, label=labels[k], kind="pure", inputs=[dict(id=f, type="u16") for f in keys],
                    outputs=[dict(id="result", type=ty)], bindings=[dict(id="result", **expression)],
                    results=[{"ref":"result"}], implementation=dict(mode="bound", symbol=name,
                      file="ratatui-core/src/layout/rect.rs"))
        nodes.append(node)
    rows = [dict(zip(keys, (dict(u16=n) for n in values))) for values in
            [(10, 20, 2, 3), (65535, 3, 1, 65535), (0, 0, 0, 0), (0, 1, 65535, 65535)]]
    examples = [dict(name=n["label"], node=n["id"], rows=rows) for n in nodes]
    fields = [key.removeprefix("self.") for key in keys]
    def size(dimension, offset):
        return op("min", dimension, op("sub_exact", {"u16": 65535}, offset))
    for method, label, inputs in [
        ("new", "Новый прямоугольник", fields),
        ("resize", "Изменить размер", [*keys, "size.width", "size.height"]),
    ]:
        name = prefix + method
        x0, y0, *_, width, height = inputs
        values = [op("identity", x0), op("identity", y0), size(width, x0), size(height, y0)]
        nodes.append(dict(id=name, label=label, kind="pure",
                          inputs=[dict(id=f, type="u16") for f in inputs],
                          outputs=[dict(id="result."+f, type="u16") for f in fields],
                          bindings=[dict(id="out_"+f, **v) for f, v in zip(fields, values)],
                          results=[{"ref":"out_"+f} for f in fields],
                          implementation=dict(mode="bound", symbol=name, file="ratatui-core/src/layout/rect.rs")))
        cases = [dict(zip(fields, r.values())) for r in rows] if method == "new" else [
            {**row, "size.width":{"u16":w0}, "size.height":{"u16":h0}}
            for row, (w0,h0) in zip(rows, [(20,40), (7,65535), (1,2), (0,0)])]
        examples.append(dict(name=label, node=name, rows=cases))
    mx, my = "margin.horizontal", "margin.vertical"
    def doubled(m):
        total = op("add_exact", u32(m), u32(m))
        return op("min", total, {"u32":65535}) if saturate_margin else total

    name = prefix + "inner"
    inputs = [*keys, mx, my]
    bindings = [dict(id="dx", **doubled(mx)), dict(id="dy", **doubled(my)),
                dict(id="outside", **op("or", op("gt", "dx", u32(w)), op("gt", "dy", u32(h))))]
    inside = [clamped(x, mx), clamped(y, my),
              op("sub_exact", w, op("cast:u16", "dx")),
              op("sub_exact", h, op("cast:u16", "dy"))]
    bindings.extend(dict(id="out_"+f, **op("if", "outside", {"u16":0}, value))
                    for f, value in zip(fields, inside))
    nodes.append(dict(id=name, label="Внутренние отступы", kind="pure",
                      inputs=[dict(id=f, type="u16") for f in inputs],
                      outputs=[dict(id="result."+f, type="u16") for f in fields], bindings=bindings,
                      results=[{"ref":"out_"+f} for f in fields],
                      implementation=dict(mode="bound", symbol=name, file="ratatui-core/src/layout/rect.rs")))
    cases = [dict(zip(inputs, ({"u16":v} for v in row))) for row in [
        (10,20,80,60,3,4), (0,0,65535,20,32768,1), (0,0,10,10,5,5), (0,0,10,10,6,1)]]
    examples.append(dict(name="Отступы", node=name, rows=cases))
    terms = {"self.x":"x", "self.y":"y", "self.width":"Ширина", "self.height":"Высота",
             "size.width":"Новая ширина", "size.height":"Новая высота",
             mx:"По горизонтали", my:"По вертикали", "dx":"Отступы по ширине", "dy":"Отступы по высоте",
             "outside":"Не помещается", "out_x":"x", "out_y":"y", "out_width":"Ширина", "out_height":"Высота"}
    terms.update({"result.x":"x", "result.y":"y", "result.width":"Ширина", "result.height":"Высота"})
    terms.update({n["id"] + "#step":"Пример" for n in nodes})
    if not saturate_margin:
        nodes[-1]["observe"] = {"Площадь": op("mul_exact", u32("result.width"), u32("result.height"))}
        nodes[-1]["note"] = ("В документации Ratatui при слишком больших отступах обещана нулевая площадь. "
                             "Для эксперимента мы потребовали больше — обнулить ещё и координаты, и оба размера. Код библиотеки не меняли.")
        return dict(format=6, entry=name, nodes=nodes[-1:], scenarios=examples[-1:], terms=terms)
    def edge(which, rect=keys):
        return op("call:"+prefix+which, *rect)

    def method(k, label, args, bindings, ports, cases):
        name = prefix+k
        nodes.append(dict(id=name, label=label, kind="pure",
                          inputs=[dict(id=f, type="u16") for f in args], outputs=ports,
                          bindings=[dict(id=f, **expr) for f, expr in bindings],
                          results=[{"ref":f} for f, _ in bindings[-len(ports):]],
                          implementation=dict(mode="bound", symbol=name, file="ratatui-core/src/layout/rect.rs")))
        examples.append(dict(name=label, node=name, rows=cases))
        terms[name+"#step"] = "Пример"

    def subtract(a,b):
        return op("sub_exact",a,op("min",a,b))
    method("outer","Внешние отступы",inputs,[
        ("right",edge("right")), ("bottom",edge("bottom")),
        ("out_x",subtract(x,mx)), ("out_y",subtract(y,my)),
        ("out_width",op("sub_exact",clamped("right",mx),"out_x")),
        ("out_height",op("sub_exact",clamped("bottom",my),"out_y")),
    ],nodes[-1]["outputs"],cases)

    def any_of(first, *rest):
        test = first
        for other_test in rest:
            test = op("or",test,other_test)
        return test

    other = ["other."+k for k in fields]
    ox, oy, _, _ = other
    edge_rows = [*rows]
    edge_rows[1] = dict(zip(keys, ({"u16":v} for v in [65534,3,2,5])))
    def extend(args, extras):
        return [{**r, **dict(zip(args, ({"u16":v} for v in rest)))} for r,rest in zip(edge_rows,extras,strict=True)]
    boolean = [dict(id="result",type="bool")]
    method("intersects","Пересечение",[*keys,*other],[
        ("right",edge("right")),("bottom",edge("bottom")),
        ("other_right",edge("right",other)),("other_bottom",edge("bottom",other)),
        ("apart",any_of(op("ge",x,"other_right"),op("ge",ox,"right"),op("ge",y,"other_bottom"),op("ge",oy,"bottom"))),
        ("result",op("not","apart")),
    ],boolean,extend(other,[(11,21,2,2),(65533,2,2,4),(0,0,0,0),(1,2,1,1)]))
    px,py = "position.x","position.y"
    method("contains","Точка внутри",[*keys,px,py],[
        ("right",edge("right")), ("bottom",edge("bottom")),
        ("outside",any_of(op("ge",px,"right"),op("lt",px,x),op("ge",py,"bottom"),op("lt",py,y))),
        ("result",op("not","outside")),
    ],boolean,extend([px,py],[(11,21),(65534,4),(0,0),(65535,65535)]))
    terms[prefix+"contains#outside"] = "Точка за границей"
    terms.update({"right":"Справа","bottom":"Снизу","other_right":"Справа у второго",
                  "other_bottom":"Снизу у второго","apart":"Разделены","result":"Ответ",
                  px:"x точки", py:"y точки", **{f:"Второй · "+terms[k] for f,k in zip(other,keys)}})
    return dict(format=6, entry=prefix+"right", nodes=nodes, scenarios=examples, terms=terms)


def ratatui(tmp, repo, out):
    state = runpy.run_path(str(HERE.parent / "reviews/state/run.py"))
    sha = state["COMMITS"]["after"]
    root = tmp / "ratatui"
    data = sp.check_output(["git", "-C", repo, "archive", sha])
    with tarfile.open(fileobj=io.BytesIO(data)) as archive:
        archive.extractall(root, filter="data")
    state["check_archive"](repo, sha, root)
    os.environ["CARGO_NET_OFFLINE"] = "true"
    buffer = (root/"ratatui-core/src/buffer/buffer.rs").read_text()
    checked_exit(tmp,buffer.splitlines()[354],signed=False)
    args = ["--mir", "--package", "ratatui-core", "--budget", "30s"]
    contract = root / "circuit.json"
    targets = ["new", "resize", "inner", "outer", "intersects", "contains", "offset"]
    derived = circuit(root, "lift", *args, *(x for k in targets for x in ["--entry", "layout::rect::Rect::"+k]))
    imported = {n["id"].split("::")[-1]:n for n in derived["nodes"]}
    assert set(imported) == set(targets) | {"right","bottom"}
    assert {k for k,n in imported.items() if n["kind"] != "pure"} == {"offset"}
    assert [p["id"] for p in imported["resize"]["inputs"]][-2:] == ["size.width", "size.height"]
    contract.write_text(json.dumps(derived))
    check = circuit(root, "verify", *args, "--strict", "--json", expect=3)
    assert {c["node"].split("::")[-1]: c["status"] for c in check["checks"]} == {
        k: "open" if k=="offset" else "proved" for k in imported}
    print("Ratatui", sha, "compiled import ·",len(imported)-1,"replayed · offset open")

    spec = rect_rules()
    contract.write_text(json.dumps(spec, ensure_ascii=False))
    verify = ["verify", *args, "--native", "--strict", "--json"]
    for flags in [["--overflow", "checked"], ["--release", "--overflow", "wrapping"]]:
        report = circuit(root, *verify, *flags)
        assert len(report["checks"]) == len(spec["nodes"])
        for c in report["checks"]:
            assert c["method"] == "rustc-mir" and c["status"] == "proved", c["reason"]
            assert c["proof"]["safety"]["right"] == "proved"
            rows = c["native"]["observations"]
            assert len(rows) == 4 and all(r["differs"] is False for r in rows)
            if c["node"].endswith("::resize"):
                assert [v["u16"] for v in rows[0]["actual"]["values"]] == [10,20,20,40]
            if c["node"].endswith(("::new", "::resize")):
                assert [v["u16"] for v in rows[1]["actual"]["values"]] == [65535, 3, 0, 65532]
            if c["node"].endswith("::inner"):
                assert [v["u16"] for v in rows[1]["actual"]["values"]] == [32768, 1, 0, 18]
            if c["node"].endswith("::outer"):
                assert [v["u16"] for v in rows[0]["actual"]["values"]] == [7,16,86,68]
            if c["node"].endswith(("::intersects","::contains")):
                assert rows[1]["actual"]["values"] == [{"bool":True}]
        print("Ratatui", flags, len(report["checks"]), "proved,",sum(len(c["native"]["observations"]) for c in report["checks"]), "native observations",
              {k:report[k] for k in ["build_ms", "elapsed_ms", "native_ms"]})

    alternative = rect_rules(saturate_margin=False)
    contract.write_text(json.dumps(alternative, ensure_ascii=False))
    for flags in [["--overflow", "checked"], ["--release", "--overflow", "wrapping"]]:
        html = ["--html", str(root / "rect-inner.html")] if out and "--release" not in flags else []
        report = circuit(root, *verify, *flags, *html, expect=1)
        c, = report["checks"]
        assert c["status"] == "refuted"
        area, = c["observables"]
        assert area["name"] == "Площадь" and area["status"] == "proved", area["reason"]
        assert sp.check_output([os.environ["CIRCUIT_Z3"], "-in", "-smt2"], input=area["smt"], text=True).strip() == "unsat"
        proof = c["proof"]
        script = proof["exact_condition"]["smt"]
        assert sp.check_output([os.environ["CIRCUIT_Z3"], "-in", "-smt2"], input=script, text=True).strip() == "unsat"
        rows = c["native"]["observations"]
        assert any(o["inputs"] == c["example"]["inputs"] and o["differs"] is True for o in rows)
        chosen = alternative["scenarios"][0]["rows"][1]
        edge = next(o for o in rows if o["inputs"] == chosen)
        assert [v["u16"] for v in edge["expected"]["values"]] == [0,0,0,0]
        assert [v["u16"] for v in edge["actual"]["values"]] == [32768,1,0,18]
        print("Ratatui", flags, "unchanged inner vs stricter rule · refuted · area equal · both queries replayed",
              report["elapsed_ms"], "ms", proof["queries"], "queries on the full result")
        if html:
            (out / "rect-inner.html").write_bytes((root / "rect-inner.html").read_bytes())

    path = root / "ratatui-core/src/layout/rect.rs"
    source = path.read_text()
    target = "pub const fn right(self) -> u16 {\n        self.x.saturating_add(self.width)"
    assert source.count(target) == 1
    path.write_text(source.replace(target, target.replace("saturating_add", "wrapping_add")))
    spec["nodes"][0]["label"] = "Правая граница"
    spec["nodes"][0]["note"] = "В копии Ratatui изменён только метод right. Выберите другой пример, чтобы увидеть последствия для вызывающих методов."
    for n in spec["nodes"]:
        if n["id"].endswith(("::outer","::contains","::intersects")):
            n["note"] = "Этот метод не меняли. Расхождение пришло из расчёта правой границы в экспериментальной копии Ratatui."
    contract.write_text(json.dumps(spec, ensure_ascii=False))
    html = ["--html", str(root / "rect-change.html")] if out else []
    report = circuit(root, *verify, "--overflow", "checked", *html, expect=1)
    diff = [c for c in report["checks"] if c["status"] != "proved"]
    assert {c["node"].split("::")[-1] for c in diff} == {"right","outer","intersects","contains"}
    for check in diff:
        assert check["status"] == "refuted", check["reason"]
        witness = check["example"]["inputs"]
        rows = check["native"]["observations"]
        assert any(o["inputs"] == witness and o["differs"] is True for o in rows), check["node"]
    observations = next(c for c in diff if c["node"]==spec["entry"])["native"]["observations"]
    edge = next(o for o in observations if o["inputs"] == spec["scenarios"][0]["rows"][1])
    assert edge["expected"]["values"] == [{"u16": 65535}] and edge["actual"]["values"] == [{"u16": 0}]
    print("Ratatui · one injected wrap refuted in right and three callers · 0 instead of 65535 on x=65535, width=1")
    if out:
        (out / "rect-change.html").write_bytes((root / "rect-change.html").read_bytes())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, default=ROOT / "target/release/circuit")
    parser.add_argument("--html", type=Path, help="Write offline demonstrations into this directory")
    parser.add_argument("--ratatui", type=Path, help="Local ratatui Git clone for compiling the pinned library")
    parser.add_argument("--datafusion", type=Path, help="DataFusion source tree at 30bea7d1, for the date_trunc excerpt")
    args = parser.parse_args()
    BIN = args.bin.resolve()
    if "CIRCUIT_Z3" not in os.environ:
        bundled = ROOT / ".tools/bin/z3"
        z3 = str(bundled) if bundled.is_file() else shutil.which("z3")
        if not z3:
            parser.error("Install Z3 on PATH or set CIRCUIT_Z3")
        os.environ["CIRCUIT_Z3"] = z3
    if args.html:
        try:
            args.html.mkdir(parents=True)
        except FileExistsError:
            parser.error(f"HTML output directory already exists: {args.html}")
    with TemporaryDirectory() as folder:
        tmp = Path(folder)
        reports = [reorder(tmp), arithmetic(tmp)]
        can(tmp)
        write_back(tmp, args.html)
        double_buffer(tmp, args.html)
        compare_profiles(tmp)
        if args.datafusion:
            source = args.datafusion.resolve()/"datafusion/functions/src/datetime/date_trunc.rs"
            if command("git","hash-object",source).strip()!="5a7b31c9d9391ac23fd633bd2bd853671c349e4f":
                raise ValueError("Unexpected date_trunc source")
            checked_exit(tmp,source.read_text().splitlines()[882],signed=True)
        if args.ratatui:
            ratatui(tmp, args.ratatui.resolve(), args.html)
    if args.html:
        ui = (ROOT / "apps/studio/dist/index.html").read_text()
        payload = json.dumps(dict(reading=reports, offline=True, readOnly=True), ensure_ascii=False, separators=(",", ":"))
        payload = payload.replace("&", r"\u0026").replace("<", r"\u003c").replace(">", r"\u003e")
        assert ui.count("<head>") == 1
        (args.html / "rust-paths.html").write_text(ui.replace(
            "<head>", '<head><script id="circuit-data" type="application/json">' + payload + '</script>', 1))
