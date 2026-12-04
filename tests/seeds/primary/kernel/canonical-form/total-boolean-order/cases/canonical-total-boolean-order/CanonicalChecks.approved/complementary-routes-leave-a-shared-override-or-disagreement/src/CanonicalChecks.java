class CanonicalChecks {
    static boolean approved(boolean address, boolean balance, boolean consent) {
        return (address & (consent | !balance)) | (!address & (consent | balance));
    }
}
