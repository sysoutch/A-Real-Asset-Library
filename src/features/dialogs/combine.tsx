import { useState, type FormEvent } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/dialog";
import { renewAll } from "@/lib/actions";
import { api, messageOf } from "@/lib/api";
import { useBrowse } from "@/stores/browse";
import { useDialogs } from "@/stores/dialogs";

/** Makes one material of textures, or gives a material another name. */
export function Combine({ ids, first }: { ids: number[]; first: string }) {
  const [name, setName] = useState(first);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const close = () => useDialogs.getState().close();
  const rename = ids.length === 1;
  const save = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    try {
      const id = await api.combineTextures(ids, name);
      await renewAll();
      useBrowse.getState().reveal(id);
      close();
    } catch (problem) {
      setError(messageOf(problem));
      setBusy(false);
    }
  };
  const verb = rename ? "Rename" : "Combine";
  return (
    <Dialog
      title={rename ? "Rename material" : `Combine ${ids.length} assets into a material`}
      about={
        rename
          ? "Only the name in the library changes. The files keep theirs."
          : "The app goes by the file names to tell what each texture is for. You can correct that afterwards. The files stay as they are."
      }
      onClose={close}
      actions={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button variant="primary" type="submit" form="combine" disabled={busy || !name.trim()}>{verb}</Button>
        </>
      }
    >
      <form id="combine" onSubmit={(event) => void save(event)}>
        <label htmlFor="material-name" className="mb-1.5 block font-medium">Name</label>
        <Input
          id="material-name"
          autoFocus
          value={name}
          maxLength={120}
          aria-invalid={error !== null}
          aria-describedby="material-name-error"
          onFocus={(event) => event.target.select()}
          onChange={(event) => { setName(event.target.value); setError(null); }}
        />
        <p id="material-name-error" role="alert" className="mt-1.5 min-h-[18px] text-danger">{error}</p>
      </form>
    </Dialog>
  );
}
