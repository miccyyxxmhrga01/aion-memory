"""Independent per-user queue runner. Only claims explicit Aion project jobs."""
import os
import time

from filelock import FileLock, Timeout

from .team_store import alive, home, launch, read


def poll() -> None:
    for record in home().glob("*/job.json"):
        try:
            key = record.parent.name
            if alive(key):
                continue
            with FileLock(str(record.parent / "control.lock"), timeout=0):
                job = read(key)
                if job.state == "queued" and not (record.parent / "command").exists():
                    launch(key)
        except (Timeout, ValueError, OSError):
            continue


def main() -> None:
    try:
        with FileLock(str(home() / "runner.lock"), timeout=0):
            (home() / "runner.pid").write_text(str(os.getpid()))
            try:
                while not (home() / "shutdown").exists():
                    poll()
                    time.sleep(2)
            finally:
                (home() / "shutdown").unlink(missing_ok=True)
                (home() / "runner.pid").unlink(missing_ok=True)
    except Timeout:
        return


if __name__ == "__main__":
    main()
