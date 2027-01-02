"""Measures the memory of the app, and how soon its first picture is there. Linux only: it reads /proc.

    cargo build --release --features sample --manifest-path native/Cargo.toml
    python3 native/scripts/bench.py native/target/release/harnex

It shows its sample chat at 1180 x 780 with the picture made by the processor, five times.
The memory is the share of the process and everything it started (PSS), at its highest.
"""
import os, statistics, subprocess, sys, tempfile, time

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


def main():
    program = os.path.abspath(sys.argv[1])
    middle = lambda rows, at: statistics.median(row[at] for row in rows)
    span = lambda rows, at: f"{min(row[at] for row in rows):.0f} to {max(row[at] for row in rows):.0f}"
    drawn, less = native(program), bare(program)
    print(f"drawn       memory {middle(drawn, 0):.0f} MB ({span(drawn, 0)})   picture written {middle(drawn, 1):.0f} ms ({span(drawn, 1)})")
    print(f"not drawn   memory {middle(less, 0):.0f} MB ({span(less, 0)})")
    print(f"size of the program   {os.path.getsize(program) / 1e6:.0f} MB")


main()
