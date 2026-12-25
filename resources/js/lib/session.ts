import { forgetReports } from './stats';

let active = false;

export function rememberSession(user: string | null) {
    active = !!user;
}

/** The person ended the session. The next person on this computer must not see the reports. */
export function endSession() {
    active = false;
    forgetReports();
}

/** The login page came with no logout, for example after a logout in another tab. */
export function sessionExpired() {
    return active;
}
