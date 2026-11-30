class MissingQuota extends RuntimeException {}
class CanonicalQuota {
    static int smaller(boolean manual, boolean verified, boolean urgent) {
        if (manual && !verified) { return 7; }
        else if (manual && urgent) { return 9; }
        else if (!manual) { return 3; }
        else { throw new MissingQuota(); }
    }
}
