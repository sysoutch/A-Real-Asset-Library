import {
  AnimationMixer, Box3, BoxGeometry, CanvasTexture, CylinderGeometry, EquirectangularReflectionMapping, GridHelper, Group,
  LineBasicMaterial, LoopRepeat, Mesh, MeshBasicMaterial, MeshNormalMaterial, MeshStandardMaterial, NeutralToneMapping, PerspectiveCamera,
  PlaneGeometry, RepeatWrapping, Scene, ShadowMaterial, SphereGeometry, SRGBColorSpace, Timer, Vector3, WebGLRenderer,
  type AnimationAction, type BufferGeometry, type DirectionalLight, type Material, type Object3D, type Texture,
} from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { ANGLE, frame } from "./camera";
import { buildMaterial, type MaterialParts } from "./material";
import { Bones, boxOf, clay, discard, openModel, jointsOf, outlineOf, type Dress, type Opened } from "./open";
import { aim, keyLight, STUDIO_BRIGHTNESS, studioLight } from "./studio";

export type Shade = "material" | "clay" | "normals" | "uv";
export type Shape = "sphere" | "cube" | "cylinder" | "plane";

export interface Look {
  shade: Shade;
  wire: boolean;
  grid: boolean;
  bones: boolean;
  /** 1 is as it comes. */
  brightness: number;
  /** Turns the light around, in degrees. */
  turn: number;
  /** Shows the picture that the light comes from. */
  surroundings: boolean;
}

export interface Playing {
  clips: { name: string; seconds: number }[];
  clip: number;
  time: number;
  running: boolean;
}

/** So wide is the shape that a material is shown on, in repeats of its textures. */
const REPEATS: Record<Shape, [number, number]> = { sphere: [2, 1], cube: [1, 1], cylinder: [3, 1], plane: [1, 1] };

/** The controls lie over so many pixels at the bottom. */
const FOOT = 104;
/** A movement is looked at so many times to know how much room it takes. */
const POSES = 8;
/** One that goes further than so many times its size is not shown whole. */
const FAR = 2.5;

/** One scene with one thing in it, drawn only when something changes. */
export class Stage {
  /** Told about each step of a movement. */
  onPlay: (now: Playing) => void = () => {};

  private readonly renderer: WebGLRenderer;
  private readonly scene = new Scene();
  private readonly camera = new PerspectiveCamera(ANGLE, 1);
  private readonly controls: OrbitControls;
  private readonly light: DirectionalLight = keyLight();
  private readonly floor = new Mesh(new PlaneGeometry(1, 1), new ShadowMaterial({ opacity: 0.32, depthWrite: false }));
  private readonly timer = new Timer();
  private readonly studio: Texture;
  private readonly size: ResizeObserver;

  private object: Object3D | null = null;
  private box = new Box3();
  private points: Vector3[] = [];
  private grid: GridHelper | null = null;
  private bones: Bones | null = null;
  private wires: Mesh[] = [];
  private own = new Map<Mesh, Material | Material[]>();
  private replaced: Material | null = null;
  private lightPicture: Texture | null = null;
  private wanted = 0;
  private mixer: AnimationMixer | null = null;
  private action: AnimationAction | null = null;
  private opened: Opened | null = null;
  private clip = 0;
  private frameId = 0;
  private gone = false;
  private inMeters = false;
  private room = 1;
  private repeats = 1;
  private shape: Shape = "sphere";
  private look: Look = { shade: "material", wire: false, grid: true, bones: false, brightness: 1, turn: 0, surroundings: false };

  constructor(private readonly place: HTMLElement) {
    this.renderer = new WebGLRenderer({ alpha: true, antialias: true });
    this.renderer.toneMapping = NeutralToneMapping;
    this.renderer.shadowMap.enabled = true;
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.renderer.domElement.className = "block size-full outline-none";
    place.append(this.renderer.domElement);
    this.studio = studioLight(this.renderer);
    this.scene.environment = this.studio;
    this.floor.rotation.x = -Math.PI / 2;
    this.floor.receiveShadow = true;
    this.scene.add(this.light, this.light.target, this.floor);
    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.enableDamping = true;
    this.controls.dampingFactor = 0.12;
    this.controls.zoomToCursor = true;
    this.controls.addEventListener("change", this.draw);
    this.renderer.domElement.addEventListener("dblclick", this.fit);
    this.size = new ResizeObserver(this.resize);
    this.size.observe(place);
    this.resize();
  }

  private resize = () => {
    const { clientWidth: width, clientHeight: height } = this.place;
    if (width === 0 || height === 0) return;
    this.renderer.setSize(width, height, false);
    this.camera.aspect = width / height;
    this.camera.setViewOffset(width, height, 0, FOOT / 2, width, height);
    this.room = Math.max(0.5, 1 - FOOT / height);
    this.camera.updateProjectionMatrix();
    this.draw();
  };

  /** Asks for one more picture. */
  draw = () => {
    if (!this.frameId && !this.gone) this.frameId = requestAnimationFrame(this.step);
  };

  private step = (time: number) => {
    this.frameId = 0;
    this.timer.update(time);
    // Damping goes on for a while, and tells so by a change.
    this.controls.update();
    if (this.mixer && this.action && !this.action.paused) {
      this.mixer.update(Math.min(this.timer.getDelta(), 0.1));
      this.tell();
      this.draw();
    }
    this.renderer.render(this.scene, this.camera);
  };

  private take(object: Object3D, points: Vector3[]) {
    this.object = object;
    this.box = boxOf(object);
    this.points = points;
    this.scene.add(object);
    this.settle();
    this.fit();
    this.applyLook();
  }

  /** Puts the floor, the light and the grid where the object is. */
  private settle() {
    const size = this.box.getSize(new Vector3());
    const reach = Math.max(size.length(), 1e-6);
    this.floor.scale.setScalar(reach * 8);
    this.floor.position.set(...this.box.getCenter(new Vector3()).toArray());
    this.floor.position.y = this.box.min.y - reach / 5000;
    this.placeLight();
    this.dropGrid();
    this.makeGrid(Math.max(size.x, size.z));
    this.controls.minDistance = reach / 100;
    this.controls.maxDistance = reach * 20;
  }

  private placeLight() {
    if (this.box.isEmpty()) return;
    aim(this.light, this.box);
    const { position, target } = this.light;
    position.sub(target.position).applyAxisAngle(new Vector3(0, 1, 0), (this.look.turn * Math.PI) / 180).add(target.position);
  }

  /** Squares of 1, 10 or 100 of something, whichever suits the size. */
  private makeGrid(width: number) {
    const square = 10 ** Math.round(Math.log10(Math.max(width, 1e-6) / 4));
    const count = 2 * Math.ceil((width * 1.5) / square / 2 + 1);
    this.grid = new GridHelper(square * count, count, 0x8a8a8a, 0x8a8a8a);
    const material = this.grid.material as LineBasicMaterial;
    material.transparent = true;
    material.opacity = 0.28;
    material.depthWrite = false;
    this.grid.position.set(0, this.floor.position.y, 0);
    this.grid.visible = this.look.grid;
    this.scene.add(this.grid);
    this.gridSquare = square;
  }
  private gridSquare = 1;

  /** How wide a square of the grid is, in meters if that is known. */
  get square(): { width: number; inMeters: boolean } {
    return { width: this.gridSquare, inMeters: this.inMeters };
  }

  async showModel(url: string, format: string, dresses: Dress[], turned: boolean): Promise<Opened | null> {
    const mine = (this.wanted += 1);
    const opened = await openModel(url, format, this.renderer, dresses, turned);
    // Meanwhile somebody went on to the next.
    if (this.gone || mine !== this.wanted) {
      discard(opened.object);
      return null;
    }
    this.clear();
    this.opened = opened;
    this.turned = turned;
    let { object } = opened;
    const { toMeters } = opened;
    this.inMeters = toMeters !== null;
    if (toMeters !== null && toMeters !== 1) {
      // Everything is shown in meters, so that the grid tells the truth.
      const group = new Group();
      group.scale.setScalar(toMeters);
      group.add(object);
      object = group;
    }
    this.take(object, outlineOf(object));
    if (opened.clips.length > 0) {
      this.mixer = new AnimationMixer(opened.object);
      this.play(0);
    }
    this.tell();
    return opened;
  }

  async showMaterial(parts: MaterialParts, shape: Shape, repeats: number): Promise<string[]> {
    const mine = (this.wanted += 1);
    const { material, lost } = await buildMaterial(this.renderer, parts);
    if (this.gone || mine !== this.wanted) {
      material.dispose();
      return [];
    }
    this.clear();
    this.repeats = repeats;
    this.shape = shape;
    const mesh = new Mesh(shapeOf(shape, repeats), material);
    mesh.castShadow = mesh.receiveShadow = true;
    if (shape === "plane") mesh.rotation.x = -Math.PI / 2;
    this.take(mesh, []);
    return lost;
  }

  /** Another shape for the same material, without loading it again. */
  reshape(shape: Shape, repeats: number) {
    if (!(this.object instanceof Mesh) || (shape === this.shape && repeats === this.repeats)) return;
    const { material } = this.object;
    const own = this.own.get(this.object) ?? material;
    this.undress();
    this.object.geometry.dispose();
    this.scene.remove(this.object);
    this.dropGrid();
    const mesh = new Mesh(shapeOf(shape, repeats), own);
    mesh.castShadow = mesh.receiveShadow = true;
    if (shape === "plane") mesh.rotation.x = -Math.PI / 2;
    this.shape = shape;
    this.repeats = repeats;
    this.take(mesh, []);
  }

  /** A mirror and a white ball, which show best what light does. */
  showBalls() {
    this.wanted += 1;
    this.clear();
    const group = new Group();
    const ball = new SphereGeometry(0.5, 64, 32);
    const mirror = new Mesh(ball, new MeshStandardMaterial({ color: 0xffffff, metalness: 1, roughness: 0.02 }));
    const white = new Mesh(ball.clone(), new MeshStandardMaterial({ color: 0xcccccc, roughness: 0.9 }));
    mirror.position.x = -0.6;
    white.position.x = 0.6;
    for (const mesh of [mirror, white]) mesh.castShadow = mesh.receiveShadow = true;
    group.add(mirror, white);
    this.take(group, []);
  }

  /** Turns it from lying to standing and further, for files that do not say where up is. */
  tip() {
    if (!this.object) return;
    this.rotate(this.object, new Vector3(1, 0, 0), -Math.PI / 2);
  }

  /** Shows a model from its other side, or from the usual one again. */
  turnAround(turned: boolean) {
    if (!this.object || !this.opened || turned === this.turned) return;
    this.turned = turned;
    this.rotate(this.object, new Vector3(0, 1, 0), Math.PI);
  }
  private turned = false;

  private rotate(object: Object3D, axis: Vector3, angle: number) {
    object.rotateOnWorldAxis(axis, angle);
    this.box = boxOf(object);
    this.points = outlineOf(object);
    this.settle();
    this.fit();
  }

  /** The whole thing in view, from the usual side. */
  fit = () => {
    if (this.box.isEmpty()) return;
    const target = frame(this.camera, this.box, this.points, undefined, undefined, this.room);
    this.controls.target.copy(target);
    this.controls.update();
    this.draw();
  };

  /** Light out of a picture, or that of the studio with `null`. */
  async setLight(url: string | null) {
    this.lightWanted = url;
    let picture: Texture | null = null;
    if (url) {
      const { HDRLoader } = await import("three/addons/loaders/HDRLoader.js");
      picture = await new HDRLoader().loadAsync(url);
      picture.mapping = EquirectangularReflectionMapping;
    }
    if (this.gone || this.lightWanted !== url) return picture?.dispose();
    this.lightPicture?.dispose();
    this.lightPicture = picture;
    this.applyLook();
  }
  private lightWanted: string | null = null;

  setLook(look: Look) {
    this.look = look;
    this.applyLook();
  }

  private applyLook() {
    const { look, scene } = this;
    const picture = this.lightPicture;
    const angle = (look.turn * Math.PI) / 180;
    scene.environment = picture ?? this.studio;
    scene.environmentIntensity = (picture ? 1 : STUDIO_BRIGHTNESS) * look.brightness;
    scene.environmentRotation.set(0, angle, 0);
    scene.background = picture && look.surroundings ? picture : null;
    scene.backgroundIntensity = look.brightness;
    scene.backgroundRotation.set(0, angle, 0);
    // A picture of the sky has its own sun.
    this.light.intensity = (picture ? 0 : 1.5) * look.brightness;
    this.placeLight();
    this.floor.visible = !picture;
    if (this.grid) this.grid.visible = look.grid;
    this.undress();
    if (look.shade !== "material") this.replace(look.shade);
    if (look.wire) this.addWires();
    if (this.object && (look.bones || this.opened?.measured.meshes === 0)) {
      this.bones = new Bones(this.object);
      this.scene.add(this.bones);
    }
    this.draw();
  }

  private meshes(): Mesh[] {
    const all: Mesh[] = [];
    this.object?.traverse((part) => part instanceof Mesh && all.push(part));
    return all;
  }

  private replace(shade: Shade) {
    const material =
      shade === "clay" ? clay() : shade === "normals" ? new MeshNormalMaterial() : new MeshStandardMaterial({ map: checkers(), roughness: 0.8 });
    this.replaced = material;
    for (const mesh of this.meshes()) {
      this.own.set(mesh, mesh.material);
      mesh.material = material;
    }
  }

  private addWires() {
    const material = new MeshBasicMaterial({
      color: 0x0c0c0d, wireframe: true, transparent: true, opacity: 0.55, polygonOffset: true, polygonOffsetFactor: -1, toneMapped: false,
    });
    for (const mesh of this.meshes()) {
      const wire = mesh.clone(false);
      wire.material = material;
      wire.castShadow = wire.receiveShadow = false;
      // The same movement as the mesh that it lies on.
      if (mesh.morphTargetInfluences) wire.morphTargetInfluences = mesh.morphTargetInfluences;
      mesh.parent?.add(wire);
      this.wires.push(wire);
    }
  }

  /** Takes off everything that only a way of looking has put on. */
  private undress() {
    for (const [mesh, material] of this.own) mesh.material = material;
    this.own.clear();
    if (this.replaced instanceof MeshStandardMaterial) this.replaced.map?.dispose();
    this.replaced?.dispose();
    this.replaced = null;
    for (const wire of this.wires) wire.removeFromParent();
    (this.wires[0]?.material as Material | undefined)?.dispose();
    this.wires = [];
    this.bones?.removeFromParent();
    this.bones?.dispose();
    this.bones = null;
  }

  /** Looks at the whole movement to know how much room it takes. */
  private spread(seconds: number) {
    if (!this.mixer || !this.action || !this.object) return;
    const start = new Box3();
    const all = new Box3();
    const points: Vector3[] = [];
    for (let index = 0; index < POSES; index += 1) {
      this.action.time = (seconds * index) / POSES;
      this.mixer.update(0);
      this.object.updateMatrixWorld(true);
      const now = outlineOf(this.object, 1500);
      // Without a body, the bones say it.
      if (now.length === 0) now.push(...jointsOf(this.object));
      if (index === 0) start.setFromPoints(now);
      all.setFromPoints([...points, ...now]);
      const far = all.getSize(new Vector3()).length() > FAR * start.getSize(new Vector3()).length();
      if (index > 0 && far) break;
      points.push(...now);
    }
    this.action.time = 0;
    this.mixer.update(0);
    if (points.length === 0) return;
    this.points = points;
    this.box.setFromPoints(points);
    this.settle();
    this.fit();
  }

  play(clip: number) {
    if (!this.mixer || !this.opened) return;
    this.action?.stop();
    this.clip = clip;
    this.action = this.mixer.clipAction(this.opened.clips[clip]).setLoop(LoopRepeat, Infinity).play();
    this.spread(this.action.getClip().duration);
    this.run(true);
  }

  run(running: boolean) {
    if (!this.action) return;
    this.action.paused = !running;
    this.timer.reset();
    this.tell();
    this.draw();
  }

  seek(time: number) {
    if (!this.mixer || !this.action) return;
    this.action.paused = true;
    this.action.time = time;
    // Updating by nothing puts everything where it is at this time.
    this.mixer.update(0);
    this.tell();
    this.draw();
  }

  private tell() {
    this.onPlay({
      clips: this.opened?.clips.map(({ name, duration }) => ({ name, seconds: duration })) ?? [],
      clip: this.clip,
      time: this.action?.time ?? 0,
      running: Boolean(this.action && !this.action.paused),
    });
  }

  private dropGrid() {
    this.grid?.removeFromParent();
    this.grid?.dispose();
    this.grid = null;
  }

  private clear() {
    this.undress();
    this.dropGrid();
    this.mixer?.stopAllAction();
    this.mixer = this.action = this.opened = null;
    this.clip = 0;
    if (this.object) {
      this.scene.remove(this.object);
      discard(this.object);
    }
    this.object = null;
    this.box = new Box3();
    this.points = [];
    this.inMeters = false;
    this.tell();
  }

  dispose() {
    this.clear();
    this.gone = true;
    cancelAnimationFrame(this.frameId);
    this.size.disconnect();
    this.controls.dispose();
    this.lightPicture?.dispose();
    this.studio.dispose();
    this.floor.geometry.dispose();
    this.floor.material.dispose();
    this.light.dispose();
    this.renderer.dispose();
    // There can only be a few of these at a time.
    this.renderer.forceContextLoss();
    this.renderer.domElement.remove();
  }
}

function shapeOf(shape: Shape, repeats: number): BufferGeometry {
  const geometry = {
    sphere: () => new SphereGeometry(0.5, 128, 64),
    cube: () => new BoxGeometry(0.8, 0.8, 0.8),
    cylinder: () => new CylinderGeometry(0.4, 0.4, 0.8, 96),
    plane: () => new PlaneGeometry(1.2, 1.2),
  }[shape]();
  // On the shape and not on the textures, since several textures share one.
  const [across, down] = REPEATS[shape];
  const uv = geometry.getAttribute("uv");
  for (let index = 0; index < uv.count; index += 1) uv.setXY(index, uv.getX(index) * across * repeats, uv.getY(index) * down * repeats);
  return geometry;
}

/** Shows how a texture would lie on a model: squares should be squares, and of one size. */
function checkers(): Texture {
  const canvas = document.createElement("canvas");
  const side = 512;
  const count = 8;
  canvas.width = canvas.height = side;
  const pen = canvas.getContext("2d")!;
  const square = side / count;
  pen.font = `600 ${square * 0.36}px "Instrument Sans Variable", sans-serif`;
  pen.textAlign = "center";
  pen.textBaseline = "middle";
  for (let row = 0; row < count; row += 1) {
    for (let column = 0; column < count; column += 1) {
      const light = (row + column) % 2 === 0;
      pen.fillStyle = `hsl(${(column / count) * 300} 45% ${light ? 72 - row * 3 : 46 - row * 2}%)`;
      pen.fillRect(column * square, row * square, square, square);
      pen.fillStyle = light ? "rgb(0 0 0 / 0.6)" : "rgb(255 255 255 / 0.75)";
      pen.fillText(`${String.fromCharCode(65 + column)}${row + 1}`, (column + 0.5) * square, (row + 0.5) * square);
    }
  }
  const texture = new CanvasTexture(canvas);
  texture.colorSpace = SRGBColorSpace;
  texture.wrapS = texture.wrapT = RepeatWrapping;
  texture.anisotropy = 8;
  return texture;
}
