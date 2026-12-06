#!/usr/bin/env python3
"""Exercise isolated Rune picker helper with actual headless dialog requests.

Build the temporary harness from file-picker-harness.rs and file_picker.rs
using the native manifest plus rune/native-file-dialog. Set
CAMPAIGN_FILE_PICKER_BIN to that harness executable; no campaign host or
campaign package is changed by this verifier.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

binary=os.environ["CAMPAIGN_FILE_PICKER_BIN"]
out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True,exist_ok=True)
fixture=Path(tempfile.mkdtemp(prefix="picker-fixture-",dir=out))
source=fixture/"Existing.campaign"
source.mkdir()
(source/"campaign.sqlite").write_bytes(b"synthetic marker; no real database required")
artwork=fixture/"Artwork.PNG"
artwork.write_bytes(b"synthetic file; content never read by picker")
save=fixture/"New.Story"
copy=fixture/"Backup Draft"
events=[]
def tap(t,key):
    events.append(dict(t=t,window="gm",type="tap",key=key,hold=.04))
def answer(t,path=None):
    item=dict(t=t,window="gm",type="file-dialog" if path else "file-dialog-cancel")
    if path:item["path"]=str(path)
    events.append(item)
tap(.2,"open-picker");answer(.6,source)
tap(1.0,"open-picker");answer(1.4)
tap(1.8,"save-picker");answer(2.2,save)
tap(2.6,"mock-saved")
tap(3.0,"copy-picker");answer(3.4,copy)
tap(3.8,"image-picker");answer(4.2,artwork)
tap(4.6,"image-picker");answer(5.0)
script=fixture/"journey.json"
script.write_text(json.dumps(dict(events=events)))

def capture(name,t):
    subprocess.run([binary,"--window","gm","--scale","1","--script",str(script),
                    "--at",str(t),"--tree",str(out/f"{name}.json"),"--snap",str(out/f"{name}.png")],
                    check=True)
    return json.loads((out/f"{name}.json").read_text())

def value(tree,key):
    return next(e.get("text","") for e in tree["elements"] if e.get("key")==key)

folder=capture("folder-dialog",.45)
assert folder["fileDialog"]["kind"]=="folder" and not folder["fileDialog"]["filters"]
opened=capture("cancel-kept-open",1.55)
assert value(opened,"open-path")==str(source) and "Canceled" in value(opened,"status")
save_dialog=capture("save-dialog",2.05)
assert save_dialog["fileDialog"]["kind"]=="save"
assert save_dialog["fileDialog"]["fileName"]=="Lantern Crossing.campaign",save_dialog["fileDialog"]
copy_dialog=capture("copy-dialog",3.2)
assert copy_dialog["fileDialog"]["kind"]=="save"
assert copy_dialog["fileDialog"]["fileName"]=="Lantern Crossing copy.campaign",copy_dialog["fileDialog"]
image_dialog=capture("image-dialog",4.0)
assert image_dialog["fileDialog"]["kind"]=="open"
assert image_dialog["fileDialog"]["filters"],image_dialog["fileDialog"]
final=capture("all-candidates",5.2)
assert value(final,"open-path")==str(source)
assert value(final,"save-path")==str(save)+".campaign"
assert value(final,"copy-path")==str(copy)+".campaign"
assert value(final,"image-path")==str(artwork)
assert "Canceled" in value(final,"status")
assert not (fixture/"New.Story.campaign").exists()
assert not (fixture/"Backup Draft.campaign").exists()
assert (source/"campaign.sqlite").read_bytes()==b"synthetic marker; no real database required"
assert artwork.read_bytes()==b"synthetic file; content never read by picker"
print(f"Native headless folder/save/copy/image request, cancellation and no writes verified: {out}")
