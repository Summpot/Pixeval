export interface GalleryCard {
  page: number;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface GalleryAnchor {
  page: number;
  fraction: number;
}

export function columnCount(width: number, minimum = 155) {
  return Math.max(1, Math.min(8, Math.floor(width / minimum)));
}

export function waterfallLayout(ratios: number[], width: number, minimum = 155, footerHeight = 40) {
  const count = columnCount(width, minimum);
  const columns: GalleryCard[][] = Array.from({ length: count }, () => []);
  const heights = Array<number>(count).fill(0);
  const cell = width / count;
  const cards = ratios.map((ratio, page) => {
    const column = heights.indexOf(Math.min(...heights));
    // Keep both panoramic and very long pages easy to select. The image
    // itself uses contain and is never cropped to these gallery bounds.
    const preview = Math.max(1, cell - 12) * Math.max(0.5, Math.min(2.5, ratio));
    const card = { page, x: column * cell, y: heights[column], width: cell, height: Math.ceil(preview) + footerHeight };
    columns[column].push(card);
    heights[column] += card.height;
    return card;
  });
  return { cards, columns, height: Math.max(...heights) };
}

export type WaterfallLayout = ReturnType<typeof waterfallLayout>;

export function continuousLayout(ratios: number[], width: number): WaterfallLayout {
  let y = 0;
  const cards = ratios.map((ratio, page) => {
    const height = Math.max(32, Math.ceil(width * ratio));
    const card = { page, x: 0, y, width, height };
    y += height;
    return card;
  });
  return { cards, columns: [cards], height: y };
}

// Each column is ordered and has no gaps. Skip all cards ending before
// the viewport without walking the rest of a large archive on every scroll.
function firstAt(column: GalleryCard[], y: number) {
  let low = 0;
  let high = column.length;
  while (low < high) {
    const mid = Math.floor((low + high) / 2);
    if (column[mid].y + column[mid].height <= y) low = mid + 1;
    else high = mid;
  }
  return low;
}

// The same keyed rows stay mounted between adjacent card edges. Keep the
// array identity until an edge crosses either end of the overscan window.
export function visibleWindow(layout: WaterfallLayout) {
  let cards: GalleryCard[] = [];
  let lowerTop = Infinity, upperTop = -Infinity;
  let lowerBottom = Infinity, upperBottom = -Infinity;
  return (top: number, bottom: number) => {
    if (top >= lowerTop && top < upperTop && bottom > lowerBottom && bottom <= upperBottom) return cards;
    lowerTop = lowerBottom = -Infinity;
    upperTop = upperBottom = Infinity;
    const next: GalleryCard[] = [];
    for (const column of layout.columns) {
      const first = firstAt(column, top);
      if (first > 0) {
        const previous = column[first - 1];
        lowerTop = Math.max(lowerTop, previous.y + previous.height);
      }
      if (first < column.length) {
        upperTop = Math.min(upperTop, column[first].y + column[first].height);
      }
      let end = first;
      while (end < column.length && column[end].y < bottom) next.push(column[end++]);
      if (end > first) lowerBottom = Math.max(lowerBottom, column[end - 1].y);
      if (end < column.length) upperBottom = Math.min(upperBottom, column[end].y);
    }
    cards = next.sort((a, b) => a.page - b.page);
    return cards;
  };
}

export function anchorAt(layout: WaterfallLayout, y: number): GalleryAnchor {
  const top = Math.max(0, Math.min(y, layout.height - 1));
  // Of the cards crossing the top edge, keep the one starting nearest it.
  let chosen: GalleryCard | undefined;
  for (const column of layout.columns) {
    const card = column[firstAt(column, top)];
    if (card && (!chosen || card.y > chosen.y)) chosen = card;
  }
  if (!chosen) return { page: 0, fraction: 0 };
  return { page: chosen.page, fraction: (top - chosen.y) / chosen.height };
}
