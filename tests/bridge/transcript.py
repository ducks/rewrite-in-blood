"""Print a redacted replay of an owned demo."""
import json
from pathlib import Path
import sys

run = json.loads((Path(sys.argv[1])/"demo.json").read_bytes())
shadow = run["broken"]["shadow"]
event = shadow["trace"][0]
print("Recorded replay · synthetic lease")
print("Deadline",event["rust"],"(Rust),",event["blood"],"(Blood),",event["decision"],"(caller)")
print("Deliveries of A",sum(row[1]=="A" for row in shadow["visible"]["effects"]))
print("Broken build selected",run["broken"]["selected"])
print("Repaired Blood calls",run["candidate"]["counts"]["candidate_calls"])
print("Rust calls in candidate mode",run["candidate"]["counts"]["original_calls"])
print("Ordered deliveries",*[row[1] for row in run["candidate"]["visible"]["effects"]])
print("Rollback launch attempts",run["rollback"]["counts"]["launch_attempts"])
print("Same caller",run["before"]==run["after"])
