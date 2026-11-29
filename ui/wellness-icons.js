window.WellnessIcons = (() => {
  const shapes = {
    drop: '<path d="M12 2.7c-1.8 2.8-7.4 9.6-7.4 13.2a7.4 7.4 0 0 0 14.8 0C19.4 12.3 13.8 5.5 12 2.7z" fill="currentColor" stroke="none"/>',
    breath: '<path d="M2 9c5-2 10 2 14 0 3.5-1.6 2.4-6.8-.8-6.3-1.5.2-2.3 1.4-2.1 2.8M2 13c6-2.1 11 2.8 16.8.8 1.8-.6 2.7-2 2.8-3.6M2 17c3.8-1 7.7-.1 9.8 1.2 2.7 1.7 1 4.7-1.1 3.7"/>',
    stretch: '<circle cx="12" cy="4" r="2"/><path d="m4 7 8 3 8-3m-8 3v5m0 0-5 7m5-7 5 7"/>',
    walk: '<circle cx="15" cy="4" r="2"/><path d="m6 13 2-4 5-2 3 5 4 1m-8-4-2 6 4 3 2 4m-6-7-4 7"/>',
    sun: '<circle cx="12" cy="12" r="4.4"/><path d="M12 1v3m0 16v3M1 12h3m16 0h3M4.2 4.2l2 2m11.6 11.6 2 2m0-15.6-2 2M6.2 17.8l-2 2"/>',
    heart: '<path d="M12 21S2.3 15.2 2.3 8.9C2.3 3 9 2 12 7c3-5 9.7-4 9.7 1.9C21.7 15.2 12 21 12 21z"/>',
    leaf: '<path d="M4 16C1.5 6 12 5.8 20.5 2.8 22 13 19 21 9 20m-6 2c3-6.7 7.4-11.4 13-14"/>',
    cup: '<path d="M3 8h14v7.2a5.3 5.3 0 0 1-5.3 5.3H8.3A5.3 5.3 0 0 1 3 15.2V8zm14 1h2a3 3 0 0 1 0 6h-2M7 3v2m5-3v3"/>',
    check: '<path d="m5 12 4.5 5L20 5.5"/>',
    clock: '<circle cx="12" cy="12" r="9"/><path d="M12 6v6l4 2"/>'
  };
  function shape(key) { return shapes[key] || shapes.drop; }
  return { shape, markup(key) {
    return '<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">' + shape(key) + '</svg>';
  }};
})();
