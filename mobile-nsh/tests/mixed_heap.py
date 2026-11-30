"""Sample 40 additional warm mixed-media visits on the same Android test process.

Run mixed_flow.py SERIAL warm --passes 8 first and pass its recorded PID.
Provide a new output directory and the local Perfetto trace_processor_shell.
"""
import argparse
import csv
import json
import subprocess
import sys
import time
import uuid
from pathlib import Path

from chapter_turns import Device, PACKAGE


def capture(serial, pid, output, processor, repeat_ugoira=False):
    device = Device(serial)
    if not serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Require an Android test emulator")
    if device.shell("pidof", PACKAGE) != str(pid):
        raise RuntimeError("The warm process is no longer running")
    output.mkdir(parents=True, exist_ok=False)
    config = output / "heap.pbtxt"
    config.write_text(f"""buffers {{ size_kb: 32768 fill_policy: RING_BUFFER }}
data_sources {{ config {{
  name: "android.heapprofd"
  heapprofd_config {{
    pid: {pid}
    sampling_interval_bytes: {32768 if repeat_ugoira else 65536}
    shmem_size_bytes: 16777216
    continuous_dump_config {{ dump_phase_ms: 0 dump_interval_ms: {5000 if repeat_ugoira else 10000} }}
  }}
}} }}
duration_ms: 1200000
write_into_file: true
""", encoding="utf-8")
    token = "pixeval-mixed-" + uuid.uuid4().hex
    remote_config = "/data/misc/perfetto-configs/" + token + ".pbtxt"
    remote_trace = "/data/misc/perfetto-traces/" + token + ".pftrace"
    trace = output / ("short.pftrace" if repeat_ugoira else "mixed.pftrace")
    device.adb("push", str(config), remote_config)
    try:
        startup = device.shell("perfetto", "--background-wait", "--txt", "-c", remote_config, "-o", remote_trace)
        (output / "recorder.txt").write_text(startup, encoding="utf-8")
        ids = [line.strip() for line in startup.splitlines() if line.strip().isdecimal()]
        if len(ids) != 1:
            raise RuntimeError(f"Unexpected Perfetto response: {startup}")
        tracing_pid = ids[0]
        (output / "recording.json").write_text(json.dumps({
            "serial": serial, "application_pid": pid, "recorder_pid": tracing_pid,
            "device_trace": remote_trace, "device_config": remote_config,
        }, indent=2), encoding="utf-8")
        try:
            with (output / "visits.log").open("w", encoding="utf-8") as log:
                workload = ["--repeat-ugoira", "--rounds", "12"] if repeat_ugoira else ["--rounds", "20", "--passes", "2"]
                subprocess.run([sys.executable, "-X", "utf8", "-u", str(Path(__file__).with_name("mixed_flow.py")),
                                serial, "warm", *workload, "--continue-pid", str(pid)],
                               stdout=log, stderr=subprocess.STDOUT, check=True, timeout=1080)
        finally:
            def recorder_running():
                return device.shell("sh", "-c", f"'cat /proc/{tracing_pid}/comm 2>/dev/null || true'") == "perfetto"

            if recorder_running():
                device.shell("kill", "-TERM", tracing_pid)
            end = time.monotonic() + 30
            while recorder_running():
                if time.monotonic() > end:
                    raise RuntimeError("Perfetto did not finish the trace")
                time.sleep(.3)
            device.adb("pull", remote_trace, str(trace))
            if trace.stat().st_size:
                device.shell("rm", "-f", remote_trace)
    finally:
        device.shell("rm", "-f", remote_config)

    analyze(trace, pid, output, processor)


def analyze(trace, pid, output, processor):
    def query(name, sql):
        result = subprocess.check_output([processor, "query", "--format", "csv", trace, sql], encoding="utf-8")
        (output / (name + ".csv")).write_text(result, encoding="utf-8")
        return list(csv.DictReader(result.splitlines()))

    profile = query("profile", """
WITH RECURSIVE images(id) AS (
  SELECT c.id FROM stack_profile_callsite c JOIN stack_profile_frame f ON c.frame_id=f.id
  WHERE f.name='com.longbridge.nsh.Images.decode'
  UNION SELECT c.id FROM stack_profile_callsite c JOIN images i ON c.parent_id=i.id
)
SELECT p.pid, COUNT(DISTINCT a.ts) AS snapshots, SUM(a.size) AS net_bytes,
       SUM(CASE WHEN a.callsite_id IN images THEN a.size ELSE 0 END) AS decode_net_bytes,
       SUM(CASE WHEN a.callsite_id IN images AND a.size>0 THEN a.size ELSE 0 END) AS decode_allocated_bytes,
       SUM(CASE WHEN a.callsite_id IN images AND a.size<0 THEN -a.size ELSE 0 END) AS decode_freed_bytes,
       COUNT(DISTINCT CASE WHEN a.callsite_id IN images THEN a.callsite_id END) AS decode_callsites
FROM heap_profile_allocation a JOIN process p USING(upid)
WHERE a.heap_name='libc.malloc' GROUP BY p.pid""")
    stats = query("stats", """SELECT name,severity,value FROM stats
        WHERE name LIKE 'heapprofd%' OR (severity IN ('error','data_loss') AND value>0)""")
    query("mappings", "SELECT id,name,build_id,exact_offset,start_offset,load_bias FROM stack_profile_mapping ORDER BY id")
    query("top-stacks", """
WITH RECURSIVE largest AS (
  SELECT callsite_id, SUM(size) AS net FROM heap_profile_allocation
  WHERE heap_name='libc.malloc' GROUP BY callsite_id HAVING SUM(size)>0
  ORDER BY net DESC, callsite_id LIMIT 10
), stack(site,id,depth) AS (
  SELECT callsite_id,callsite_id,0 FROM largest
  UNION ALL SELECT s.site,c.parent_id,s.depth+1 FROM stack s JOIN stack_profile_callsite c ON c.id=s.id
  WHERE c.parent_id IS NOT NULL
)
SELECT s.site,l.net AS site_net_bytes,s.depth,f.name,m.name AS mapping,f.rel_pc,m.build_id
FROM stack s JOIN largest l ON l.callsite_id=s.site JOIN stack_profile_callsite c ON c.id=s.id
JOIN stack_profile_frame f ON f.id=c.frame_id JOIN stack_profile_mapping m ON m.id=f.mapping
ORDER BY l.net DESC,s.site,s.depth""")
    if len(profile) != 1 or profile[0]["pid"] != str(pid) or int(profile[0]["snapshots"]) < 2:
        raise RuntimeError(f"Incomplete process profile: {profile}")
    failures = [s for s in stats if int(s["value"]) and (s["severity"] in ("error", "data_loss") or
                s["name"] in ("heapprofd_missing_packet", "heapprofd_non_finalized_profile"))]
    if failures:
        raise RuntimeError(f"Check trace integrity: {failures}")
    print(json.dumps(profile[0]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("pid", type=int)
    parser.add_argument("output", type=Path)
    parser.add_argument("processor", type=Path)
    parser.add_argument("--repeat-ugoira", action="store_true",
                        help="profile 12 visits to the same two-frame animation after three isolated warm-up visits")
    args = parser.parse_args()
    capture(args.serial, args.pid, args.output, args.processor.resolve(strict=True), args.repeat_ugoira)
