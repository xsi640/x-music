(() => {
  for (const host of document.querySelectorAll('.wave-bars')) {
    const count = Number(host.dataset.bars || 48);
    const progress = Number(host.dataset.progress || 40);
    let seed = Number(host.dataset.seed || 7);
    const random = () => {
      seed = (seed * 1664525 + 1013904223) % 4294967296;
      return seed / 4294967296;
    };
    const fragment = document.createDocumentFragment();
    for (let index = 0; index < count; index++) {
      const bar = document.createElement('i');
      const envelope = 0.55 + 0.45 * Math.sin((index / Math.max(count - 1, 1)) * Math.PI);
      const height = Math.round(18 + (0.24 + random() * 0.62) * envelope * 82);
      bar.style.setProperty('--h', `${height}%`);
      if ((index / count) * 100 <= progress) bar.className = 'on';
      fragment.appendChild(bar);
    }
    host.appendChild(fragment);
  }
})();
