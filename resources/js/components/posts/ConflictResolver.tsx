import { useId, useState } from 'react';

import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { RadioGroup } from '../Choice';
import { Form } from '../Form';
import { Button } from '../ui';
import { mapPictures } from './blocks';
import { PostBody } from './PostBody';
import type { Choice, PictureBlock, PostBlock } from './types';

/** A block as it is stored: a picture is named by its file, without an address. */
export type StoredBlock =
    | Exclude<PostBlock, PictureBlock>
    | { type: 'image'; key: string; media: number; alt: string; caption?: string | null; full_width?: boolean };

export type Piece =
    | { kind: 'clean'; block: StoredBlock }
    | { kind: 'conflict'; key: string; mine: StoredBlock | null; theirs: StoredBlock | null };

export interface Conflict {
    version: number;
    pieces: Piece[];
    language: string;
    topics: string[];
    choice: Choice;
    pictures: PictureBlock[];
    /** The text the server holds. */
    theirs: PostBlock[];
}

type Side = 'mine' | 'theirs' | 'both';

/** The blocks that the chosen sides make, in order. */
export function resolved(pieces: Piece[], sides: Record<string, Side>, fresh: () => string): StoredBlock[] {
    const blocks = pieces.flatMap((piece): StoredBlock[] => {
        if (piece.kind === 'clean') return [piece.block];
        const side = sides[piece.key] ?? 'both';
        const theirs = side !== 'mine' && piece.theirs ? [piece.theirs] : [];
        let mine = side !== 'theirs' && piece.mine ? [piece.mine] : [];
        // Kept side by side, one of the two needs a key of its own.
        if (theirs.length > 0) mine = mine.map((block) => ({ ...block, key: fresh() }));

        return [...theirs, ...mine];
    });
    // One picture can stand in a post once.
    const seen = new Set<number>();

    return once(blocks, seen);
}

function once(blocks: StoredBlock[], seen: Set<number>): StoredBlock[] {
    return blocks.flatMap((block): StoredBlock[] => {
        if (block.type === 'columns') {
            const columns = block.columns.map((column) => ({
                blocks: once(column.blocks, seen) as PostBlock[],
            }));

            return [{ ...block, columns }];
        }
        if (block.type !== 'image') return [block];
        if (seen.has(block.media)) return [];
        seen.add(block.media);

        return [block];
    });
}

/** The pictures inside columns get their addresses back. */
const described = (block: Exclude<StoredBlock, { type: 'image' }>, pictures: PictureBlock[]) =>
    mapPictures([block], (picture) => {
        const file = pictures.find((it) => it.media === picture.media);

        return file ? { ...file, ...picture, url: file.url, width: file.width, height: file.height } : null;
    })[0] ?? block;

function Version({ title, block, pictures }: { title: string; block: StoredBlock | null; pictures: PictureBlock[] }) {
    const t = useT();

    return (
        <div className="version-side">
            <h3 className="font-semibold">{title}</h3>
            {block === null ? (
                <p className="muted label-icon">
                    <AppIcon name="delete" />
                    {t('posts.block_removed')}
                </p>
            ) : block.type === 'image' ? (
                <p className="label-icon break-words">
                    <AppIcon name="photo" />
                    {t('posts.picture_with', { alt: block.alt || t('posts.no_description') })}
                </p>
            ) : (
                <PostBody blocks={[described(block, pictures)]} level={3} />
            )}
        </div>
    );
}

/** The same draft changed in two places: the two versions of each block side by side. */
export function ConflictResolver({
    conflict,
    busy,
    onResolve,
}: {
    conflict: Conflict;
    busy: boolean;
    onResolve: (sides: Record<string, Side>) => void;
}) {
    const t = useT();
    const id = useId();
    const [sides, setSides] = useState<Record<string, Side>>({});
    const clashes = conflict.pieces.filter((piece) => piece.kind === 'conflict');

    return (
        <section className="card-body form-stack conflict">
            <Form
                title={t('posts.conflict_title')}
                icon="compare"
                intro={
                    <p role="alert" className="muted">
                        {clashes.length === 0 ? t('posts.conflict_merged') : t('posts.conflict_text')}
                    </p>
                }
                onSubmit={() => onResolve(sides)}
            >
                {clashes.map((piece, index) =>
                    piece.kind === 'conflict' ? (
                        <div key={piece.key} className="form-stack">
                            <div className="side-by-side">
                                <Version
                                    title={t('posts.conflict_mine')}
                                    block={piece.mine}
                                    pictures={conflict.pictures}
                                />
                                <Version
                                    title={t('posts.conflict_theirs')}
                                    block={piece.theirs}
                                    pictures={conflict.pictures}
                                />
                            </div>
                            <RadioGroup
                                label={t('posts.conflict_keep', { number: index + 1 })}
                                name={`${id}-${piece.key}`}
                                value={sides[piece.key] ?? 'both'}
                                options={[
                                    { value: 'mine', label: t('posts.keep_mine'), icon: 'edit' },
                                    { value: 'theirs', label: t('posts.keep_theirs'), icon: 'devices' },
                                    { value: 'both', label: t('posts.keep_both'), icon: 'merge' },
                                ]}
                                onChange={(side) => setSides({ ...sides, [piece.key]: side as Side })}
                            />
                        </div>
                    ) : null,
                )}
                <Button icon="save" busy={busy}>
                    {t('posts.conflict_apply')}
                </Button>
            </Form>
        </section>
    );
}
