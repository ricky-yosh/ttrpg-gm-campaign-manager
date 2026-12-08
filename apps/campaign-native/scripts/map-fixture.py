"""Create synthetic map fixture only at a new location via real campaign CLI."""
import base64,json,os,struct,subprocess,sys,zlib
from pathlib import Path
path=Path(sys.argv[1])
assert not path.exists()
host=os.environ.get("CAMPAIGN_HOST","target/debug/campaign")
p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
serial=0
rev=0
def call(method, **params):
    global serial,rev
    serial+=1
    p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
    msg=json.loads(p.stdout.readline())
    assert "result" in msg,msg
    result=msg["result"]
    if isinstance(result,dict): rev=result.get("revision",rev)
    return result
def edit(method,**params): return call(method,expectedRevision=rev,**params)
def chunk(tag,data):return struct.pack(">I",len(data))+tag+data+struct.pack(">I",zlib.crc32(tag+data))
w,h=400,300
rows=[]
for y in range(h):
    row=bytearray([0])
    for x in range(w):
        if x<w//2:
            rgb=(26+(x//20%2)*7,97+(y//20%2)*9,100) if x%40>2 and y%40>2 else (90,148,139)
        else: rgb=(210,20,173)
        row.extend(rgb)
    rows.append(row)
png=b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",w,h,8,2,0,0,0))+chunk(b"IDAT",zlib.compress(b"".join(rows)))+chunk(b"IEND",b"")
edit("campaign.new",name="Map demonstration (synthetic)")
loc=edit("location.create",name="PRIVATE_LOCATION_CANARY")["location"]["id"]
npc=edit("npc.create",name="PRIVATE_MAP_TOKEN")["npc"]["id"]
edit("campaign.save",path=str(path))
prepared=call("asset.prepareImage",base64=base64.b64encode(png).decode())
asset=call("asset.import",data=prepared["dataUrl"])["url"]
mid=edit("map.create",name="PRIVATE_MAP_TITLE_CANARY",kind="City",image={"type":"img","url":asset},width=w,height=h,pins=[{"id":"PRIVATE_PIN_ID","x":.15,"y":.18,"label":"PRIVATE_PIN_CANARY","locationId":loc,"destinationMapId":None}],party={"x":.33,"y":.82})["map"]["id"]
left=edit("token.create",mapId=mid,sourceKind="npc",sourceId=npc,x=.25,y=.35)["token"]["id"]
right=edit("token.create",mapId=mid,sourceKind="npc",sourceId=npc,x=.75,y=.35)["token"]["id"]
edit("map.visibility.setTitle",mapId=mid,publicTitle="Lantern Road")
for token,label in [(left,"Scout"),(right,"FOG_HIDDEN_CANARY")]:
    edit("map.visibility.set",mapId=mid,target={"kind":"token","tokenId":token},visible=True,publicLabel=label)
edit("map.fog.paint",mapId=mid,mode="reveal",rects=[{"min":{"x":0,"y":0},"max":{"x":.5,"y":1}}])
edit("campaign.save")
p.stdin.close(); assert p.wait()==0
print(json.dumps({"map":mid,"left":left,"right":right}))
