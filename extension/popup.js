const form = document.querySelector("form");
const state = document.querySelector("#state");
const stopButton = document.querySelector("#stop");
const hosts = {"chatgpt.com":"ChatGPT", "claude.ai":"Claude", "gemini.google.com":"Gemini", "grok.com":"Grok"};
async function setup() {
  const [tab] = await chrome.tabs.query({active: true, currentWindow: true});
  const key = String(tab.id);
  const current = (await chrome.storage.session.get(key))[key];
  let provider;
  try {
    const site = new URL(tab.url);
    if (site.protocol === "https:") provider = hosts[site.hostname];
  } catch {}
  form.hidden = !!current || !provider;
  stopButton.hidden = !current;
  state.textContent = current ? current.state : provider
    ? "Ready for new " + provider + " turns. Existing history is skipped."
    : "Open ChatGPT, Claude, Gemini or Grok in a regular tab.";
  stopButton.onclick = async () => {
    await chrome.tabs.sendMessage(tab.id,{op:"stop"}).catch(()=>{});
    await chrome.runtime.sendMessage({op:"clear",tab:tab.id});
    window.close();
  };
  form.onsubmit = async e => {
    e.preventDefault();
    const pairing = form.querySelector("input").value.trim();
    if (!/^\d{1,5}\.[a-zA-Z0-9_-]{43}$/.test(pairing)) {
      state.textContent = "Copy a fresh pairing code from Aion.";
      return;
    }
    const thread = crypto.randomUUID();
    try {
      await chrome.storage.session.set({[key]:{pairing,thread,provider,state:"Waiting for the next turn"}});
      await chrome.scripting.executeScript({target:{tabId:tab.id},files:["watch.js"]});
      await chrome.tabs.sendMessage(tab.id, {op:"start",provider,thread});
      await chrome.action.setBadgeBackgroundColor({tabId:tab.id,color:"#c6384f"});
      await chrome.action.setBadgeText({tabId:tab.id,text:"REC"});
      window.close();
    } catch {
      await chrome.runtime.sendMessage({op:"clear",tab:tab.id});
      state.textContent = "Reload the conversation and try again.";
    }
  };
}
setup();
