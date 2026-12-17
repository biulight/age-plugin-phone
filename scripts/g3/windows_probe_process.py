"""Windows-only lifetime and pipe management for local acceptance subprocesses."""
from contextlib import contextmanager
import ctypes as c
from ctypes import wintypes as w
import subprocess
import sys
import time


class ProbeProcessError(Exception):
    pass


def peek_progress(stream):
    # The plugin emits its message before connecting. Peek without consuming the
    # pipe so communicate() can also check for duplicate messages at exit.
    import msvcrt
    buf = c.create_string_buffer(8192)
    read, available = w.DWORD(), w.DWORD()
    if not c.windll.kernel32.PeekNamedPipe(w.HANDLE(msvcrt.get_osfhandle(stream.fileno())),
                                           buf, len(buf), c.byref(read), c.byref(available), None):
        raise ProbeProcessError()
    if available.value > len(buf):
        raise ProbeProcessError()
    return buf.raw[:read.value]


class _BasicLimits(c.Structure):
    _fields_ = [("process_time", c.c_int64), ("job_time", c.c_int64), ("flags", w.DWORD),
                ("min_ws", c.c_size_t), ("max_ws", c.c_size_t), ("process_limit", w.DWORD),
                ("affinity", c.c_size_t), ("priority", w.DWORD), ("scheduling", w.DWORD)]


class _ExtendedLimits(c.Structure):
    _fields_ = [("basic", _BasicLimits), ("io_counters", c.c_uint64 * 6),
                ("memory_limits_and_peaks", c.c_size_t * 4)]


class _Accounting(c.Structure):
    _fields_ = [("times", c.c_int64 * 4), ("faults", w.DWORD), ("total", w.DWORD),
                ("active", w.DWORD), ("terminated", w.DWORD)]


@contextmanager
def _job():
    kernel = c.windll.kernel32
    kernel.CreateJobObjectW.restype = w.HANDLE
    job = w.HANDLE(kernel.CreateJobObjectW(None, None))
    if not job:
        raise ProbeProcessError()
    try:
        limits = _ExtendedLimits()
        limits.basic.flags = 0x2000  # JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        if not kernel.SetInformationJobObject(job, 9, c.byref(limits), c.sizeof(limits)):
            raise ProbeProcessError()
        yield job
    finally:
        kernel.CloseHandle(job)


def _assign(job, pid):
    kernel = c.windll.kernel32
    kernel.OpenProcess.restype = w.HANDLE
    handle = w.HANDLE(kernel.OpenProcess(0x0101, False, pid))  # SET_QUOTA | TERMINATE
    if not handle:
        raise ProbeProcessError()
    try:
        if not kernel.AssignProcessToJobObject(job, handle):
            raise ProbeProcessError()
    finally:
        kernel.CloseHandle(handle)


def _drain(job, timeout=10):
    kernel = c.windll.kernel32
    counts = _Accounting()
    end = time.monotonic() + timeout
    stopping = False
    while kernel.QueryInformationJobObject(job, 1, c.byref(counts), c.sizeof(counts), None):
        if counts.active == 0:
            return
        if not stopping:
            if not kernel.TerminateJobObject(job, 1):
                raise ProbeProcessError()
            stopping = True
        if time.monotonic() >= end:
            break
        time.sleep(0.05)
    raise ProbeProcessError()


# Don't let age start (or spawn a plugin) until this launcher belongs to our
# private job. Nothing is looked up on PATH except the plugin by age itself.
_LAUNCH = """import subprocess, sys
if sys.stdin.buffer.read(1) != b'1':
    sys.exit(125)
try:
    result = subprocess.run(sys.argv[1:], input=sys.stdin.buffer.read())
except OSError:
    sys.exit(125)
# Never truncate a Windows crash status to an ordinary age rejection.
sys.exit(result.returncode if result.returncode in (0, 1) else 125)
"""


@contextmanager
def managed_process(command, *, data=b"", **kwargs):
    # Close the job before Popen closes its pipes, even if draining fails.
    # A descendant could otherwise keep a timed-out reader thread blocked.
    with subprocess.Popen([sys.executable, "-I", "-S", "-c", _LAUNCH, *command],
                          stdin=subprocess.PIPE, **kwargs) as child:
        try:
            with _job() as job:
                _assign(job, child.pid)
                try:
                    child.stdin.write(b"1" + data)
                    child.stdin.close()
                    child.stdin = None
                    yield child
                finally:
                    _drain(job)
        finally:
            if child.poll() is None:
                child.kill()
            child.wait(timeout=10)
