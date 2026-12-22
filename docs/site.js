const model = document.querySelector('.model');
const shot = document.querySelector('.shot');
const captions = {
  studio: document.querySelector('#detail').textContent,
  fit: '输入离地高度，或直接设定两层之间的净空。光轴穿过层板时，画布会提示可以打孔的位置。',
  drill: '在俯视、正视和侧视图检查孔心到板边的距离，设置孔径和深度，再预览打孔效果。',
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
    '四根光轴贯穿三层' + button.ariaLabel + '层板的置物架，宽 600 毫米、深 300 毫米';
});
bindGroup('.tabs button', button => {
  const name = button.dataset.image;
  const image = shot.querySelector('img');
  image.alt = 'AxisFrame ' + button.textContent;
  shot.href = image.src = name + '.webp';
  document.querySelector('#detail').textContent = captions[name];
});
