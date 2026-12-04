// PortaDesk v0.1 — frontend (plain JS, no build step).
// Talks to the Rust backend through window.__TAURI__.core.invoke
// (enabled by "withGlobalTauri": true in tauri.conf.json).

const { invoke } = window.__TAURI__.core;

const $ = (id) => document.getElementById(id);
const formMsg = $("form-msg");

function showMsg(text, ok) {
  formMsg.textContent = text;
  formMsg.className = "msg " + (ok ? "ok" : "err");
}

async function refreshPlatform() {
  try {
    const platform = await invoke("get_platform");
    const label =
      platform === "windows"
        ? "Windows — 시작 메뉴 등록 + 바탕화면 .lnk 바로가기"
        : platform === "linux"
          ? "Linux — 앱 메뉴(.desktop) 등록 + 바탕화면 바로가기"
          : platform;
    $("platform").textContent = "실행 중: " + label;
    if (platform === "windows") {
      $("menu-label").textContent = "시작 메뉴에 등록 (검색에 나옴)";
    }
  } catch (e) {
    $("platform").textContent = "플랫폼 확인 실패: " + e;
  }
}

async function refreshList() {
  const list = $("app-list");
  const hint = $("list-hint");
  let apps = [];
  try {
    apps = await invoke("list_apps");
  } catch (e) {
    hint.textContent = "목록을 불러오지 못했어: " + e;
    return;
  }
  list.innerHTML = "";
  if (apps.length === 0) {
    hint.textContent = "아직 등록된 앱이 없어.";
    hint.style.display = "";
    return;
  }
  hint.style.display = "none";
  for (const app of apps) {
    const li = document.createElement("li");

    const info = document.createElement("div");
    info.className = "app-info";
    const name = document.createElement("strong");
    name.textContent = app.name;
    const path = document.createElement("small");
    path.textContent = app.exec_path;
    const tags = document.createElement("span");
    tags.className = "app-tags";
    tags.textContent = [
      app.menu_register ? "메뉴 등록됨" : null,
      app.desktop_shortcut ? "바탕화면 바로가기 있음" : null,
    ]
      .filter(Boolean)
      .join(" · ");
    info.append(name, path, tags);

    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "danger";
    btn.textContent = "등록 해제";
    btn.addEventListener("click", async () => {
      if (!confirm(`'${app.name}' 등록을 해제할까? 메뉴 항목과 바탕화면 바로가기가 삭제돼.`)) return;
      try {
        await invoke("unregister_app", { id: app.id });
        showMsg(`'${app.name}' 등록을 해제했어.`, true);
        await refreshList();
      } catch (e) {
        showMsg("해제 실패: " + e, false);
      }
    });

    li.append(info, btn);
    list.appendChild(li);
  }
}

$("pick-exec").addEventListener("click", async () => {
  try {
    const path = await invoke("pick_executable");
    if (path) {
      $("exec-path").value = path;
      if (!$("app-name").value) {
        // 실행 파일 이름에서 기본 앱 이름 제안 (확장자 제외).
        const base = path.split(/[\\/]/).pop().replace(/\.[^.]+$/, "");
        $("app-name").value = base;
      }
    }
  } catch (e) {
    showMsg("파일 선택 실패: " + e, false);
  }
});

$("pick-icon").addEventListener("click", async () => {
  try {
    const path = await invoke("pick_icon");
    if (path) $("icon-path").value = path;
  } catch (e) {
    showMsg("아이콘 선택 실패: " + e, false);
  }
});

$("register-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  // NOTE: Rust 쪽 RegisterInput 필드명과 똑같이 snake_case로 보내야 해.
  // camelCase(execPath 등)로 보내면 Rust가 exec_path를 못 찾아서
  // "missing field `exec_path`" 에러가 나 (v0.1.0 버그).
  const input = {
    name: $("app-name").value.trim(),
    exec_path: $("exec-path").value.trim(),
    icon_path: $("icon-path").value.trim() || null,
    desktop_shortcut: $("opt-desktop").checked,
    menu_register: $("opt-menu").checked,
  };
  if (!input.name || !input.exec_path) {
    showMsg("앱 이름과 실행 파일을 입력해줘.", false);
    return;
  }
  try {
    const app = await invoke("register_app", { input });
    showMsg(`'${app.name}' 등록 완료!`, true);
    $("register-form").reset();
    $("opt-menu").checked = true;
    $("opt-desktop").checked = true;
    await refreshList();
  } catch (err) {
    showMsg("등록 실패: " + err, false);
  }
});

refreshPlatform();
refreshList();
