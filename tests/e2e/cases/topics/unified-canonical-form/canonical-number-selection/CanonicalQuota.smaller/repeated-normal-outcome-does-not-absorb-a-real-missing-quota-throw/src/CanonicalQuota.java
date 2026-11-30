class MissingQuota extends RuntimeException {}
class CanonicalQuota {
    static int smaller(boolean manual, boolean verified, boolean retry, boolean deferred) {
        if (manual) { return 7; }
        else if (verified) { return 9; }
        else if (retry) { return 7; }
        else if (deferred) { return 3; }
        else { throw new MissingQuota(); }
    }
}
