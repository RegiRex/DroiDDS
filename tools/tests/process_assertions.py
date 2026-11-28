"""CodexAstraUlt: Observe descendant cleanup without racing the kernel reaper."""

from pathlib import Path
import time


def assert_process_stopped(testcase, pid):
    """CodexAstraUlt: Observe completed exit within a fixed one-second bound.

    SIGKILL delivery, pipe closure and an orphan's final /proc state transition
    are asynchronous. Replace the single read with bounded observation rather
    than treating a transient runnable exit state as a persistent live child.
    The helper sends no signals and changes no worker deadline or containment
    policy. Only disappearance or a zombie succeeds; other read errors propagate.
    """
    deadline = time.monotonic() + 1.0
    while True:
        try:
            observed = Path(f"/proc/{pid}/stat").read_text()
        except (FileNotFoundError, ProcessLookupError):
            return
        state = observed.rsplit(") ", 1)[1].split()[0]
        if state == "Z":
            return
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            testcase.fail(f"worker descendant {pid} is still live after exit observation: {state}")
        time.sleep(min(0.01, remaining))
