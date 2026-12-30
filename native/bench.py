"""Measures the native app beside the web page it takes the place of. Linux only: it reads /proc.

    npm --prefix frontend ci && npx --prefix frontend vite build frontend --mode sample --outDir dist-sample
    cargo build --release --features sample --manifest-path native/Cargo.toml
    python3 native/bench.py native/target/release/harnex-native frontend/dist-sample

Both show their sample chat at 1180 x 780 with the picture made by the processor, five times each.
The memory is the share of each process and everything it started (PSS), at its highest.
"""
import functools, http.server, json, os, shutil, statistics, subprocess, sys, tempfile, threading, time, urllib.request

ROUNDS, SIZE = 5, (1180, 780)


def family(first):
    parents = {}
    for name in filter(str.isdigit, os.listdir("/proc")):
        try:
            parents.setdefault(int(open(f"/proc/{name}/stat").read().rsplit(")", 1)[1].split()[1]), []).append(int(name))
        except OSError:
            pass
    all_ = [first]
    for one in all_:
        all_ += parents.get(one, [])
    return all_


def memory(first):
    total = 0
    for one in family(first):
        try:
            total += next(int(line.split()[1]) for line in open(f"/proc/{one}/smaps_rollup") if line.startswith("Pss:"))
        except (OSError, StopIteration):
            pass
    return total / 1024


def watch(process, seconds):
    most, end = 0, time.time() + seconds
    while process.poll() is None and time.time() < end:
        most = max(most, memory(process.pid))
        time.sleep(0.01)
    return most


def native(program):
    rows = []
    for _ in range(ROUNDS):
        with tempfile.TemporaryDirectory() as folder:
            command = [program, "--snap", f"{folder}/a.png", "--scene", "work", "--size", "%dx%d" % SIZE]
            began = time.time()
            subprocess.run(command, check=True, capture_output=True)
            took = (time.time() - began) * 1000
            rows.append((watch(subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL), 20), took))
    return rows


def bare(program):
    """The same without a picture: the program, its fonts and the laid out page. In a process of its own, since the system only says the most of all children."""
    code = "import resource, subprocess, sys; subprocess.run(sys.argv[1:], check=True, capture_output=True); print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss / 1024)"
    command = [program, "--tree", "--scene", "work", "--size", "%dx%d" % SIZE]
    return [(float(subprocess.run([sys.executable, "-c", code, *command], check=True, capture_output=True, text=True).stdout),) for _ in range(ROUNDS)]


def web(browser, address):
    rows = []
    for _ in range(ROUNDS):
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
            began = time.time()
            process = subprocess.Popen([browser, "--headless=new", "--no-sandbox", "--disable-gpu", f"--user-data-dir={folder}", "--window-size=%d,%d" % SIZE, "--remote-debugging-port=9555", address], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            most, took = 0, None
            while time.time() < began + 6:
                most = max(most, memory(process.pid))
                if took is None:
                    try:
                        pages = json.load(urllib.request.urlopen("http://127.0.0.1:9555/json", timeout=1))
                        # The page puts its name there once it is drawn for the first time.
                        if any(page["title"].startswith("drawn") for page in pages):
                            took = (time.time() - began) * 1000
                    except OSError:
                        pass
                time.sleep(0.01)
            process.terminate()
            process.wait()
            rows.append((most, took or float("nan")))
    return rows


class Page(http.server.SimpleHTTPRequestHandler):
    MARK = b"<script>new PerformanceObserver(()=>{document.title='drawn';setInterval(()=>document.title='drawn',1)}).observe({type:'paint',buffered:true})</script></head>"

    def do_GET(self):
        if self.path != "/":
            return super().do_GET()
        body = open(os.path.join(self.directory, "index.html"), "rb").read().replace(b"</head>", self.MARK, 1)
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


def main():
    program, page = sys.argv[1:3]
    program = os.path.abspath(program)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Page, directory=page))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    browser = shutil.which("chromium") or shutil.which("google-chrome") or sys.exit("There is no Chromium here")
    middle = lambda rows, at: statistics.median(row[at] for row in rows)
    span = lambda rows, at: f"{min(row[at] for row in rows):.0f} to {max(row[at] for row in rows):.0f}"
    old, new, less = web(browser, f"http://127.0.0.1:{server.server_port}/"), native(program), bare(program)
    print(f"web page in Chromium   memory {middle(old, 0):.0f} MB ({span(old, 0)})   first picture {middle(old, 1):.0f} ms ({span(old, 1)})")
    print(f"native, drawn          memory {middle(new, 0):.0f} MB ({span(new, 0)})   picture written {middle(new, 1):.0f} ms ({span(new, 1)})")
    print(f"native, not drawn      memory {middle(less, 0):.0f} MB ({span(less, 0)})")
    print(f"size of the program    {os.path.getsize(program) / 1e6:.0f} MB")


main()
