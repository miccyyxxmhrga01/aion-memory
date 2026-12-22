async function clear(tabId) {
  await chrome.storage.session.remove(String(tabId));
  await chrome.action.setBadgeText({tabId,text:""}).catch(()=>{});
}
chrome.tabs.onRemoved.addListener(clear);
chrome.tabs.onUpdated.addListener((tabId, changes) => {
  if (changes.status === "loading") void clear(tabId);
});
async function receive(message, sender) {
  const tabId = sender.tab?.id ?? message.tab;
  if (message.op === "clear") { await clear(tabId); return; }
  if (message.op !== "snapshot" || sender.frameId !== 0 || !sender.tab) return false;
  const key = String(tabId);
  const active = (await chrome.storage.session.get(key))[key];
  if (!active || active.thread !== message.thread) return false;
  const [port,token] = active.pairing.split(".");
  let ok = false;
  try {
    const response = await fetch("http://127.0.0.1:" + Number(port) + "/turns", {
      method:"POST", redirect:"error", credentials:"omit",
      headers:{"Content-Type":"application/json","Authorization":"Bearer " + token},
      body:JSON.stringify({thread:active.thread,provider:active.provider,messages:message.messages}),
      signal:AbortSignal.timeout(6000)
    });
    ok = response.ok;
  } catch {}
  if ((await chrome.storage.session.get(key))[key]?.thread !== active.thread) return false;
  active.state = ok ? "Saved " + message.messages.length + " turns locally."
    : "Recording stopped. Check Aion, stop here and pair again.";
  await chrome.storage.session.set({[key]:active});
  if (!ok) await chrome.action.setBadgeText({tabId,text:"!"});
  return ok;
}
chrome.runtime.onMessage.addListener((message,sender,respond) => {
  receive(message,sender).then(respond,()=>respond(false));
  return true;
});
