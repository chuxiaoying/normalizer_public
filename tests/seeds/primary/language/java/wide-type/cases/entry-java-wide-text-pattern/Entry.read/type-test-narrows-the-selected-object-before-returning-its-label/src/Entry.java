class Entry {
    static String read(boolean prefer, Object primary, Object backup) {
        Object selected = prefer ? primary : backup;
        if (selected instanceof String label) {
            return "name:" + label;
        }
        return "missing";
    }
}
