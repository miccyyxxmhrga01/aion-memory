// Isolated extension context. Skip all turns that existed at the time of consent.
(() => {
  if (globalThis.aionLiveReady) return;
  globalThis.aionLiveReady = true;
  const selectors = {
    ChatGPT:['[data-message-author-role="user"]','[data-message-author-role="assistant"]'],
    Claude:['[data-testid="user-message"]','.font-claude-response, [data-testid="assistant-message"]'],
    Gemini:['user-query','model-response'],
    Grok:['[data-testid="user-message"], .message-bubble.bg-surface-l1',
          '[data-testid="assistant-message"], .message-bubble:not(.bg-surface-l1)']
  };
  let end;
  function start({provider,thread}) {
    end?.();
    const [user,assistant] = selectors[provider];
    const elements = () => [...document.querySelectorAll(user + "," + assistant)]
      .filter(el=>!el.parentElement?.closest(user + "," + assistant));
    const before = elements();
    const skipped = new WeakSet(before);
    const anchor = before.at(-1);
    let path = location.pathname;
    let active = true, sent = "", busy = false, changed = false, debounce;
    const finish = () => {
      active = false;
      clearTimeout(debounce);
      clearInterval(timer);
      observer.disconnect();
    };
    end = finish;
    const check = async () => {
      if (!active) return;
      if (location.pathname !== path) {
        if (before.length || !["/","/new","/app"].includes(path)) {
          finish();
          await chrome.runtime.sendMessage({op:"clear"});
          return;
        }
        path = location.pathname;
      }
      if (busy) { changed = true; return; }
      const nodes = elements();
      // Abandon observation if the page replaces the pre-existing thread.
      if (anchor && !nodes.includes(anchor)) {
        finish();
        await chrome.runtime.sendMessage({op:"clear"});
        return;
      }
      const messages = nodes.slice(anchor ? nodes.indexOf(anchor)+1 : 0)
        .filter(el=>!skipped.has(el))
        .map(el=>({role:el.matches(user)?"user":"assistant", text:el.innerText.trim()}))
        .filter(m=>m.text);
      const data = JSON.stringify(messages);
      if (!messages.length || data === sent) return;
      busy = true;
      try {
        if (!await chrome.runtime.sendMessage({op:"snapshot",thread,messages})) finish();
        else sent = data;
      } catch { finish(); }
      busy = false;
      if (changed) { changed = false; void check(); }
    };
    const observer = new MutationObserver(() => {
      clearTimeout(debounce);
      debounce = setTimeout(check,850);
    });
    const timer = setInterval(check,4000);
    observer.observe(document.body,{childList:true,subtree:true,characterData:true});
  }
  chrome.runtime.onMessage.addListener((m,_sender,respond)=>{
    if (m.op==="start") start(m);
    else if (m.op==="stop") end?.();
    respond(true);
  });
})();
