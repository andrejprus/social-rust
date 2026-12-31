import { useEffect, useId, useRef, type FormHTMLAttributes, type ReactNode, type Ref } from 'react';

import { throttle } from '../lib/throttle';
import { AppIcon, type IconName } from './AppIcon';
import { ThrottleNotice } from './ThrottleNotice';

const headings = { 1: 'title-page', 2: 'title-card', 3: 'font-semibold' };

type Props = Omit<FormHTMLAttributes<HTMLFormElement>, 'title' | 'onSubmit' | 'noValidate'> & {
    /** The visible heading that names the form. */
    title: string;
    icon?: IconName;
    level?: keyof typeof headings;
    headingRef?: Ref<HTMLHeadingElement>;
    /** What stands between the heading and the fields. */
    intro?: ReactNode;
    onSubmit: () => void;
};

/** The one form of the application: a heading, what to know first, then the fields. */
export function Form({
    title,
    icon,
    level = 2,
    headingRef,
    intro,
    onSubmit,
    className = '',
    children,
    ...props
}: Props) {
    const id = useId();
    const Heading = `h${level}` as const;
    const form = useRef<HTMLFormElement>(null);
    const sent = useRef(false);

    // When the answer to this form marks fields as wrong, the first of them takes the focus. The
    // event comes before the messages are on screen, so the field is looked for a frame later.
    useEffect(() => {
        const refused = () => {
            if (!sent.current) return;
            sent.current = false;
            window.requestAnimationFrame(() =>
                form.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus(),
            );
        };
        const finished = () => {
            sent.current = false;
        };
        document.addEventListener('inertia:error', refused);
        document.addEventListener('inertia:finish', finished);

        return () => {
            document.removeEventListener('inertia:error', refused);
            document.removeEventListener('inertia:finish', finished);
        };
    }, []);

    return (
        <>
            <Heading
                ref={headingRef}
                id={id}
                tabIndex={headingRef ? -1 : undefined}
                className={`${headings[level]} ${icon ? 'label-icon' : ''}`}
            >
                {icon && <AppIcon name={icon} />}
                {title}
            </Heading>
            {intro}
            <form
                {...props}
                ref={form}
                noValidate
                aria-labelledby={id}
                className={`form-stack ${className}`}
                onSubmit={(event) => {
                    event.preventDefault();
                    sent.current = true;
                    throttle.sending(id);
                    onSubmit();
                }}
            >
                {children}
                <ThrottleNotice id={id} />
            </form>
        </>
    );
}

/** A form that is a card of its own; `after` belongs to the card but not to the form. */
export function FormCard({ after, ...props }: Omit<Props, 'level'> & { after?: ReactNode }) {
    return (
        <section className="card-body form-stack">
            <Form {...props} />
            {after}
        </section>
    );
}
