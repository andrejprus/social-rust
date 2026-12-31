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
    /** Sent, and the person has not touched the form since. */
    const sent = useRef(false);

    // When the answer marks a field as wrong, the first such field takes the focus.
    useEffect(() => {
        const node = form.current;
        if (!node) return;
        const observer = new MutationObserver(() => {
            const wrong = sent.current && node.querySelector<HTMLElement>('[aria-invalid="true"]');
            if (!wrong) return;
            sent.current = false;
            wrong.focus();
        });
        observer.observe(node, { subtree: true, childList: true, attributeFilter: ['aria-invalid'] });

        return () => observer.disconnect();
    }, []);
    const untouched = () => {
        sent.current = false;
    };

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
                onPointerDownCapture={untouched}
                onKeyDownCapture={untouched}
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
