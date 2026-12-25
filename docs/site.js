const model = document.querySelector('.model');
const shot = document.querySelector('.shot');
const captions = {
  studio: document.querySelector('#detail').textContent,
  turn: '单选光轴或连接件，悬停在角度按钮上预览旋转。点击一次转一步，若会断开连接，零件会留在原位并提示原因。',
  size: '多选后打开「整体尺寸」。把架子加宽 100 毫米，横杆和层板一起加长，两侧立柱各向外移 50 毫米。',
  gap: '选中两个零件，三色标尺会标出 X、Y、Z 方向的边缘间距。可在画布底部的「展示」菜单里关闭标尺。',
  align: '多选零件后点右键，可沿 X、Y、Z 轴对齐两侧或中心。最后选中的零件保持原位，其他编组整体移动。',
  fit: '输入离地高度，或直接设定两层之间的净空。光轴穿过层板时，画布会提示可以打孔的位置。',
  drill: '拖动洞洞板边缘调整尺寸。用「四角打孔」预览安装孔，或按光轴位置打孔。导出的孔位表会单独列出安装孔。',
  list: '清单自动按规格汇总零件数量。导出 Excel，分别查看采购汇总、零件明细、孔位和板材尺寸图。'
};
function bindGroup(selector, update) {
  const buttons = document.querySelectorAll(selector);
  for (const button of buttons) {
    button.addEventListener('click', () => {
      for (const item of buttons) item.setAttribute('aria-pressed', String(item === button));
      update(button);
    });
  }
}
bindGroup('.swatches button', button => {
  model.dataset.tone = button.dataset.tone;
  document.querySelector('#model-title').textContent =
    '四根光轴贯穿三层' + button.ariaLabel + '层板，每个孔上下各有一个限位器，宽 600 毫米、深 300 毫米';
});
// Keep decoded previews ready, including on file:// and GitHub project pages.
const previews = new Map([['studio', shot.querySelector('img')]]);
function preview(name) {
  if (!previews.has(name)) {
    const image = new Image();
    image.decoding = 'async';
    image.src = name + '.webp';
    previews.set(name, image);
    image.addEventListener('error', () => previews.delete(name), {once:true});
  }
  return previews.get(name);
}
if ('IntersectionObserver' in window) {
  const preload = new IntersectionObserver(entries => {
    if (!entries.some(entry => entry.isIntersecting)) return;
    preload.disconnect();
    for (const name of Object.keys(captions)) preview(name).decode().catch(() => {});
  }, {rootMargin:'450px'});
  preload.observe(document.querySelector('#preview'));
}
let current = 'studio';
bindGroup('.tabs button', async button => {
  const name = current = button.dataset.image;
  const image = preview(name);
  try {
    await image.decode();
  } catch {
    if (name === current) {
      document.querySelector('#detail').textContent = '截图加载失败，请再点一次重试。';
    }
    return;
  }
  if (current !== name) return;
  image.alt = 'AxisFrame ' + button.textContent;
  shot.href = name + '.webp';
  shot.replaceChildren(image);
  document.querySelector('#detail').textContent = captions[name];
});

document.querySelector('a[href="#signing"]').addEventListener('click', () => {
  document.querySelector('#signing').open = true;
});
