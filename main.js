const shot = document.querySelector('#shot');
const views = document.querySelectorAll('[data-image]');
const dialog = document.querySelector('dialog');

for (const button of views) {
  button.onclick = () => {
    for (const item of views) item.setAttribute('aria-pressed', String(item === button));
    shot.src = button.dataset.image + '.jpg';
    shot.alt = button.textContent + 'の画面例';
  };
}

document.querySelector('.screen').onclick = () => {
  const large = dialog.querySelector('img');
  large.src = shot.src;
  large.alt = shot.alt;
  dialog.showModal();
};
dialog.onclick = event => {
  if (event.target === dialog) dialog.close();
};

const repo = 'gifumaster/vrc_avatar_changer3';
const summaries = {
  '0.1.22': 'タグ編集と検索を改善。最新の5件だけを取得できるようになりました。',
  '0.1.21': 'サムネイル全体を表示し、余白にぼかしを追加。',
  '0.1.20': 'お気に入り登録時も一覧の並び順を維持。',
  '0.1.19': '季節タグの編集と絞り込みに対応。アプリのアイコンを統一。'
};

async function loadReleases() {
  const response = await fetch('https://api.github.com/repos/' + repo + '/releases?per_page=10');
  if (!response.ok) return;
  const releases = [];
  for (const release of await response.json()) {
    const version = /^app-v(\d+\.\d+\.\d+)$/.exec(release.tag_name)?.[1];
    if (!version || release.draft || release.prerelease) continue;
    const url = 'https://github.com/' + repo + '/releases/';
    const installer = url + 'download/app-v' + version + '/Avatar.Changer_' + version + '_x64-setup.exe';
    if (!release.assets.some(asset => asset.state === 'uploaded' && asset.browser_download_url === installer)) continue;
    if (!releases.length) {
      document.querySelector('.download').href = installer;
      document.querySelector('#version').textContent = 'v' + version;
    }
    const item = document.createElement('li');
    const link = document.createElement('a');
    link.href = url + 'tag/app-v' + version;
    link.textContent = 'v' + version;
    item.append(link, summaries[version] || release.published_at.slice(0, 10) + ' 公開');
    releases.push(item);
    if (releases.length === 3) break;
  }
  if (releases.length) document.querySelector('#history').replaceChildren(...releases);
}

// The static links remain usable when GitHub is unavailable or rate-limited.
loadReleases().catch(() => {});
