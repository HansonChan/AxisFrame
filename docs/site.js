const model = document.querySelector('.model');
const shot = document.querySelector('.shot');
const captions = {
  aluminum: document.querySelector('#detail').textContent,
  studio: '拖动光轴，让它吸附到连接件的孔位。想在铝型材框架上加一根挂杆？把光轴支座靠近型材，就能预览推荐的转接件。',
  size: '多选零件后打开「整体尺寸」。比如把架子加宽 100 毫米，横杆和层板一起加长，两侧立柱各向外移 50 毫米。',
  fit: '层板可以按离地高度定位，也可以直接输入两层之间要留的净空。选中两个零件，还能查看三个方向的间距。',
  drill: '给洞洞板四角打孔，或按光轴位置给层板开孔。先预览孔位，确认后再应用，导出的孔位表会单独列出安装孔。',
  round: '层板和洞洞板都能做圆角。四个角可以统一设置半径，也可以只把靠人的两个角做圆，靠墙一侧保留直角。',
  share: '点「预览」换个背景，选好画面比例。导出一张 PNG 效果图，或一段展示架子各个角度的 360° 旋转视频。',
  bill: '型材要切多长、螺丝要买几颗，都能在清单里核对。导出 Excel，查看采购汇总、零件明细、孔位和板材尺寸图。'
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
const initial = document.querySelector('.tabs [aria-pressed="true"]').dataset.image;
const previews = new Map([[initial, shot.querySelector('img')]]);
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
let current = initial;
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
