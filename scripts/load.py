import asyncio,aiohttp,collections,time,statistics,sys
base='http://127.0.0.1:59459'
diff='/about/diff?from='+open('/tmp/rcfrom').read().strip()
async def phase(n,c,auth=False,cold=False):
 paths=['/showcase'] if cold else ['/about','/showcase','/community','/','/about/history',diff,'/search?q=Filian','/api/v1/query?titles=about%7Cshowcase','/api/v1/pages?limit=5','/about']
 counts=collections.Counter(); times=[]; issues=[]
 async with aiohttp.ClientSession(cookie_jar=aiohttp.CookieJar(unsafe=True),timeout=aiohttp.ClientTimeout(total=15)) as s:
  if auth:
   async with s.get(base+'/auth/dev?next=/about/edit') as r: assert 'id="editor-bar"' in await r.text(),(r.status,r.url)
  async def work(i):
   for k in range(i,n,c):
    path=paths[k%len(paths)]; a=time.monotonic()
    try:
     async with s.get(base+path,allow_redirects=False) as r:
      b=await r.read(); counts[r.status]+=1
      if r.status!=200 or (b'Filian' not in b if not path.startswith('/api') else not (await r.json())): issues.append((path,r.status,len(b)))
    except Exception as e:issues.append((path,type(e).__name__))
    times.append((time.monotonic()-a)*1000)
  start=time.monotonic()
  await asyncio.gather(*(work(i) for i in range(c)))
  times.sort()
  print(n,c,auth,cold,counts,'issues',len(issues),issues[:2],'rps',round(n/(time.monotonic()-start),1),'ms',*[round(times[int(n*p)],1) for p in [.5,.95,.99]],'max',round(max(times),1),flush=True)
  return len(issues)
async def main():
 failures=0
 for args in [(64,64,False,True),(600,12),(2000,32),(1200,64),(5000,96)]:
  failures+=await phase(*args)
 assert not failures
asyncio.run(main())
