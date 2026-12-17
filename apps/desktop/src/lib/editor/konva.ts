/** The parts of Konva's API the editor uses. */
export interface KonvaStage {
  findOne: (selector: string) => KonvaNode | null;
}

export interface KonvaNode {
  getClassName: () => string;
  name: () => string;
  getStage: () => KonvaStage;
  x: (value?: number) => number;
  y: (value?: number) => number;
  scaleX: (value?: number) => number;
  scaleY: (value?: number) => number;
  width: (value?: number) => number;
  height: (value?: number) => number;
}

export interface KonvaLayer {
  batchDraw: () => void;
  toCanvas: (config: {
    pixelRatio: number;
    x: number;
    y: number;
    width: number;
    height: number;
  }) => HTMLCanvasElement;
}

export interface KonvaTransformer {
  nodes: (nodes: KonvaNode[]) => void;
}
