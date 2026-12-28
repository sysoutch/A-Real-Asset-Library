import type { ModelFacts } from "@/lib/api";
import { formatCount, formatLength } from "@/lib/format";
import { Fact, Facts, Section } from "./parts";

/** Ways to pack a glTF that a program has to know, or it cannot open the file. */
const PACKING: Record<string, string> = {
  KHR_draco_mesh_compression: "Draco",
  EXT_meshopt_compression: "Meshopt",
  KHR_meshopt_compression: "Meshopt",
  KHR_texture_basisu: "KTX2 textures",
};

const some = (count: number | null) => (count ? formatCount(count) : null);

/** What is inside of a model, as far as its file says. */
export function Model({ model }: { model: ModelFacts }) {
  const packing = [...new Set(model.required.map((name) => PACKING[name]).filter(Boolean))].join(", ");
  const others = model.extensions.filter((name) => !PACKING[name]);
  const size = model.size?.map((side) => (model.inMeters ? formatLength(side) : Number(side.toPrecision(3)))).join(" × ");
  return (
    <Section title="Inside">
      <Facts>
        <Fact label="Triangles">{model.triangles === null ? null : formatCount(model.triangles)}</Fact>
        <Fact label="Vertices">{some(model.vertices)}</Fact>
        <Fact label="Meshes">{some(model.meshes)}</Fact>
        <Fact label="Materials">{some(model.materials)}</Fact>
        <Fact label="Textures">{some(model.textures)}</Fact>
        <Fact label="Animations">{some(model.animations)}</Fact>
        <Fact label="Bones">{some(model.bones)}</Fact>
        <Fact label="Shape keys">{some(model.morphs)}</Fact>
        <Fact label="Size">{size ? `${size}${model.inMeters ? "" : " units"}` : null}</Fact>
        <Fact label="Compression">{packing || null}</Fact>
        <Fact label="Extensions">{others.length > 0 ? others.join(", ") : null}</Fact>
        <Fact label="Made with">{model.madeWith}</Fact>
      </Facts>
    </Section>
  );
}
