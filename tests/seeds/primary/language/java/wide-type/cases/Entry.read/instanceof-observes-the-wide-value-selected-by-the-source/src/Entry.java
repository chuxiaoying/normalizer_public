class Entry {
    static boolean read(boolean fromPrimary, Object primary, Object backup) {
        Object selected = fromPrimary ? primary : backup;
        return selected instanceof String;
    }
}
