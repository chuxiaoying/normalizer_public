class CanonicalChecks {
    static int priority(boolean primary, boolean mirror, boolean witness, boolean urgent) {
        if (primary == mirror && mirror == witness) {
            if (primary != witness) {
                return urgent ? 90 : 80;
            }
        }
        return 10;
    }
}
