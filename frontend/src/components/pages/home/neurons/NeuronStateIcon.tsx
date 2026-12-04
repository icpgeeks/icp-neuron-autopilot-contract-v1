import {NeuronState} from 'frontend/src/utils/ic/nns/governance.enums';
import type {ReactNode} from 'react';

export const NeuronStateIcon = ({state}: {state: number | undefined}) => {
    let paths: ReactNode;
    switch (state) {
        case NeuronState.Locked:
            paths = (
                <>
                    <path
                        d="M5.83325 7.41675H14.1666C15.1331 7.41675 15.9166 8.20025 15.9166 9.16675V15.0001C15.9166 15.9666 15.1331 16.7501 14.1666 16.7501H5.83325C4.86676 16.7501 4.08325 15.9666 4.08325 15.0001V9.16675C4.08325 8.20025 4.86676 7.41675 5.83325 7.41675Z"
                        strokeWidth="1.5"
                    />
                    <path d="M9.9978 12.0833H10.0028" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
                    <path
                        d="M6.66675 6.66675V5.00008C6.66675 3.15913 8.15913 1.66675 10.0001 1.66675V1.66675C11.841 1.66675 13.3334 3.15913 13.3334 5.00008V7.08341"
                        strokeWidth="1.5"
                        strokeLinecap="round"
                    />
                </>
            );
            break;
        case NeuronState.Dissolved:
            paths = (
                <>
                    <path
                        d="M5.83151 7.41675H14.1623C15.1282 7.41675 15.9115 8.20004 15.9115 9.16675V15.0001C15.9115 15.9668 15.1282 16.7501 14.1623 16.7501H5.83151C4.86565 16.7501 4.08228 15.9668 4.08228 15.0001V9.16675C4.08228 8.20004 4.86565 7.41675 5.83151 7.41675Z"
                        strokeWidth="1.5"
                    />
                    <path
                        d="M12.7742 6.6665V4.25317C12.7742 2.81003 13.9441 1.64014 15.3872 1.64014V1.64014C16.8303 1.64014 18.0002 2.81003 18.0002 4.25317V4.50936"
                        strokeWidth="1.5"
                        strokeLinecap="round"
                    />
                    <path d="M9.99487 12.0833H9.99988" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
                </>
            );
            break;
        case NeuronState.Dissolving:
            paths = (
                <g fill="currentColor" stroke="none" fillRule="evenodd" clipRule="evenodd">
                    <path d="M4 3.75C3.86193 3.75 3.75 3.86193 3.75 4V12C3.75 12.1381 3.86193 12.25 4 12.25H6C6.13807 12.25 6.25 12.1381 6.25 12V9.33333C6.25 8.91912 6.58579 8.58333 7 8.58333H8.6C8.73807 8.58333 8.85 8.4714 8.85 8.33333V7C8.85 6.58579 9.18579 6.25 9.6 6.25H12C12.1381 6.25 12.25 6.13807 12.25 6V4C12.25 3.86193 12.1381 3.75 12 3.75H4ZM2.25 4C2.25 3.0335 3.0335 2.25 4 2.25H12C12.9665 2.25 13.75 3.0335 13.75 4V6C13.75 6.9665 12.9665 7.75 12 7.75H10.35V8.33333C10.35 9.29983 9.5665 10.0833 8.6 10.0833H7.75V12C7.75 12.9665 6.9665 13.75 6 13.75H4C3.0335 13.75 2.25 12.9665 2.25 12V4Z" />
                    <path d="M15 9C14.4477 9 14 9.44772 14 10V11C14 11.5523 14.4477 12 15 12H16C16.5523 12 17 11.5523 17 11V10C17 9.44772 16.5523 9 16 9H15Z" />
                    <path d="M10 14C9.44772 14 9 14.4477 9 15V16C9 16.5523 9.44772 17 10 17H11C11.5523 17 12 16.5523 12 16V15C12 14.4477 11.5523 14 11 14H10Z" />
                    <path d="M17 16C17 16.5523 16.5523 17 16 17C15.4477 17 15 16.5523 15 16C15 15.4477 15.4477 15 16 15C16.5523 15 17 15.4477 17 16Z" />
                </g>
            );
            break;
        case NeuronState.Spawning:
            paths = (
                <>
                    <path
                        d="M10 17.5C14.1421 17.5 17.5 14.1421 17.5 10C17.5 5.85786 14.1421 2.5 10 2.5C5.85786 2.5 2.5 5.85786 2.5 10C2.5 14.1421 5.85786 17.5 10 17.5Z"
                        strokeWidth="1.5"
                        strokeMiterlimit="10"
                        strokeLinecap="round"
                        strokeDasharray="3 3"
                    />
                    <path d="M10 5.625V10L13.5417 12.5" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                </>
            );
            break;
        case undefined:
        default:
            return null;
    }
    return (
        <svg
            width="1em"
            height="1em"
            viewBox="0 0 20 20"
            fill="none"
            stroke="currentColor"
            aria-hidden="true"
            focusable="false"
            style={{marginTop: 1, marginLeft: state === NeuronState.Locked ? -2 : -1}}>
            {paths}
        </svg>
    );
};
