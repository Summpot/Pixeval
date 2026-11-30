export function pageNumbers(input: string, total: number) {
  const numbers = new Set<number>();
  for (const part of input.trim().split(/[,，、]/)) {
    const match = /^(\d+)(?:\s*[-–－]\s*(\d+))?$/.exec(part.trim());
    if (!match) throw Error("works.InvalidPages");
    const first = Number(match[1]), last = Number(match[2] ?? match[1]);
    if (!Number.isSafeInteger(first) || !Number.isSafeInteger(last) || first < 1 || last < first || last > total)
      throw Error("works.PageBounds");
    for (let n=first;n<=last;n++) numbers.add(n);
  }
  return [...numbers].sort((a,b) => a-b);
}
