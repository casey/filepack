class Text {
  #header;
  #pre;
  #position;
  #scale = 1;
  #scrolled;

  constructor(header, pre) {
    this.#header = header;
    this.#pre = pre;
    this.measure();
    this.resize();
    addEventListener('resize', () => this.resize());
    addEventListener('scroll', () => this.scroll());
  }

  measure() {
    let top = this.#header.getBoundingClientRect().bottom;
    let rect = this.#pre.getBoundingClientRect();
    this.#position = (top - rect.top) / rect.height;
  }

  resize() {
    this.#pre.style.removeProperty('--scale');
    let style = getComputedStyle(this.#pre);
    let padding = parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
    let scale = Math.min((this.#pre.clientWidth - padding) / (this.#pre.scrollWidth - padding), 1);
    this.#pre.style.setProperty('--scale', scale);
    if (scale === this.#scale) {
      return;
    }
    this.#scale = scale;
    let top = this.#header.getBoundingClientRect().bottom;
    let rect = this.#pre.getBoundingClientRect();
    scrollBy(0, rect.top - (top - this.#position * rect.height));
    this.#scrolled = scrollY;
  }

  scroll() {
    if (scrollY !== this.#scrolled) {
      this.measure();
    }
  }
}

let audio = document.querySelector('audio');
let download = document.querySelector('a[download]');
let header = document.querySelector('header');
let media = document.querySelector('img, pre, video');
let next = document.querySelector('link[rel=next]');
let pre = document.querySelector('html.text pre');

let autoplay = sessionStorage.getItem('autoplay');
sessionStorage.removeItem('autoplay');

if (autoplay === location.href) {
  audio?.play();
}

if (pre) {
  new Text(header, pre);
}

audio?.addEventListener('ended', () => {
  if (next) {
    sessionStorage.setItem('autoplay', next.href);
    window.location = next.href;
  }
});

document.addEventListener('keydown', (event) => {
  if (event.altKey || event.ctrlKey || event.metaKey) {
    return;
  }

  if (event.key === 'd' && !event.repeat) {
    download.click();
  }

  if (event.key === 'f' && document.fullscreenEnabled) {
    if (document.fullscreenElement === null) {
      media.requestFullscreen();
    } else {
      document.exitFullscreen();
    }
  }
});
