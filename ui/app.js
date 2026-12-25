"use strict";
const $ = id => document.getElementById(id);
const token = location.hash.slice(1) || sessionStorage.getItem("simlecraft");
if (location.hash) {
  sessionStorage.setItem("simlecraft", token);
  history.replaceState(null, "", "/");
}

// Isometric terrain. The line between the two islands follows the live route.
function drawMap(viaRelay = false) {
  let art = "";
  const path = (d, fill) => { art += '<path d="' + d + '" fill="' + fill + '"/>'; };
  for (let x = 20; x < 495; x += 16) {
    for (let y = 10; y < 230; y += 16) path('M'+x+' '+y+'h1.5v1.5h-1.5z', '#384239');
  }
  const grass = ["#00e676", "#00974d", "#005731"];
  const rock = ["#526357", "#34483e", "#192e25"];
  function block(x,y,w,h,colors) {
    const start = "M" + x + " " + y;
    const side = "M" + x + " " + (y+w);
    const s = w / 2;
    path(side+"l"+w+" -"+s+"v"+h+"l-"+w+" "+s+"z", colors[1]);
    path(side+"l-"+w+" -"+s+"v"+h+"l"+w+" "+s+"z", colors[2]);
    path(start+"l"+w+" "+s+" -"+w+" "+s+" -"+w+" -"+s+"z", colors[0]);
  }
  function tree(x,y,h) {
    block(x,y-20,5,21,rock);
    for(let i=0;i<h;i++) block(x,y-27-i*10,20-i*4,11,grass);
  }
  function island(cx,cy,flip) {
    for(let k=0;k<=10;k++) {
      for(let i=0;i<6;i++) {
        const j=k-i;
        if(j<0 || j>5 || (i===0||i===5)&&(j===0||j===5)) continue;
        const x=cx+flip*(i-j)*19, y=cy+k*9.5;
        const height=12+((i*53+j*13)%4)*7;
        block(x,y+5,19,height,rock);
        block(x,y,19,6,(i+j*3)%4?grass:["#00c767","#008746","#00502c"]);
        if (i===1 && j===2) tree(x,y+8,4);
        if (i===2 && j===4) tree(x,y+8,3);
        if (i===3 && j===3) block(x,y+4,7,5,rock);
      }
    }
    block(cx+flip*38,cy+13,11,26,rock);
    block(cx+flip*38,cy+6,11,8,["#ddffe7","#00e676","#00a758"]);
  }
  island(122,83,1);
  island(378,58,-1);
  block(49,171,10,11,rock);
  block(439,188,12,12,grass);
  block(268,202,7,7,rock);
  art += '<path id="link" d="'+(viaRelay?'M160 92L250 29 340 67':'M160 92V74L340 49V67')+'"/>';
  if(viaRelay) block(250,20,10,10,grass);
  $("map").innerHTML = art;
}
drawMap();

let done = false;
const feed = new AbortController();
let last = "";
let relay = false;
function notice(message = "") {
  $("error").textContent = message;
  $("error").hidden = !message;
}
function selectTab(host) {
  $("hostForm").hidden = !host;
  $("joinForm").hidden = host;
  $("hostTab").setAttribute("aria-pressed", host);
  $("joinTab").setAttribute("aria-pressed", !host);
  notice();
}
$("hostTab").onclick = () => selectTab(true);
$("joinTab").onclick = () => selectTab(false);

function render(data) {
  const {state, routes = []} = data;
  const host = state === "host";
  const active = host || state === "join";
  const waiting = state === "starting";
  const viaRelay = routes.some(route => route && !route.direct);
  if (viaRelay !== relay) drawMap(relay = viaRelay);
  $("map").classList.toggle("live", routes.length > 0);
  $("setup").hidden = active || waiting || done;
  $("session").hidden = !$("setup").hidden;
  $("connected").hidden = !active;
  $("stop").hidden = done;
  if (last !== state) {
    notice(data.message);
    last = state;
  }
  if (!active) {
    $("share").value = "";
    $("status").textContent = done ? data.message : "Устанавливаем соединение…";
    $("stop").textContent = "Отменить";
    return;
  }
  $("stop").textContent = host ? "Закрыть доступ" : "Отключиться";
  $("status").textContent = host ? "Мир открыт · " + data.version + " · порт " + data.port : "Подключено к миру";
  $("shareLabel").textContent = host ? "Код приглашения" : "Адрес для Minecraft";
  const value = host ? data.invite : data.address;
  if ($("share").value !== value) $("share").value = value;
  $("hint").textContent = host ? "Передавайте код только тем, кому доверяете. Он действует до закрытия доступа." :
    "В Minecraft выберите «Сетевая игра» → «Прямое подключение» и вставьте этот адрес.";
  $("routes").replaceChildren();
  if (!routes.length) $("routes").textContent = "Ожидаем подключения друзей…";
  routes.forEach((route, i) => {
    const row = document.createElement("div");
    row.className = "route";
    const name = document.createElement("span");
    name.textContent = host ? "Гость " + (i+1) : "Маршрут";
    const stats = document.createElement("span");
    stats.textContent = route ? (route.direct ? "Напрямую" : "Через ретранслятор") + " · " + route.ms + " мс" : "Определяем…";
    row.append(name, stats);
    $("routes").append(row);
  });
}

async function action(action, params = {}) {
  const res = await fetch("/api", {
    method:"POST", signal:action === "events" ? feed.signal : undefined, headers:{"Content-Type":"application/json","X-Simlecraft":token},
    body:JSON.stringify({action,...params})
  });
  if (!res.ok) throw new Error("Проверьте данные подключения.");
  return res;
}
function finish(message) {
  done = true;
  feed.abort();
  $("quit").hidden = true;
  $("foot").textContent = "Эту вкладку можно закрыть.";
  render({state:"closed",message});
}
async function follow() {
  let failures = 0;
  while (!done) {
    try {
      const reader = (await action("events")).body.getReader();
      const decode = new TextDecoder();
      let buffer = "";
      while (!done) {
        const chunk = await reader.read();
        if (chunk.done) break;
        buffer += decode.decode(chunk.value, {stream:true});
        const lines = buffer.split("\n");
        buffer = lines.pop();
        for (const line of lines) render(JSON.parse(line));
        failures = 0;
      }
    } catch { /* Retry a transient localhost disconnect. */ }
    if (!done && ++failures >= 3) finish("Нет связи с приложением. Запустите Simlecraft снова.");
    await new Promise(resolve => setTimeout(resolve, 1200));
  }
}
function run(actionName, data) {
  notice();
  action(actionName, data).catch(e => notice(e.message));
}
$("hostForm").onsubmit = e => { e.preventDefault(); run("host",{port:+$("port").value}); };
$("joinForm").onsubmit = e => { e.preventDefault(); run("join",{code:$("code").value.trim()}); };
$("stop").onclick = () => run("stop");
$("quit").onclick = async () => {
  try { await action("quit"); finish("Приложение остановлено."); }
  catch { finish("Нет связи с приложением."); }
};
$("find").onclick = async () => {
  const button = $("find");
  button.disabled = true;
  button.textContent = "Ищем…";
  notice();
  try {
    const {port} = await (await action("find")).json();
    if (port) $("port").value = port;
    else if (!$("hostForm").hidden) notice("Мир не найден. Введите порт из чата вручную.");
  } catch(e) { notice(e.message); }
  finally { button.disabled = false; button.textContent = "Найти порт"; }
};
$("copy").onclick = async () => {
  try {
    await navigator.clipboard.writeText($("share").value);
    $("copy").textContent = "Скопировано";
  } catch {
    $("share").select();
    $("copy").textContent = "Ctrl / Cmd + C";
  }
  setTimeout(() => { $("copy").textContent = "Копировать"; },1800);
};
follow();
