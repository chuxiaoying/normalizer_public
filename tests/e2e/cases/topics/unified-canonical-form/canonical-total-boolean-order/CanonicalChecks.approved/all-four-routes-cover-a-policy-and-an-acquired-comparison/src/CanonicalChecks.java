class CanonicalChecks {
    static boolean approved(boolean policy, boolean choice, int first, int second, int cap) {
        int selected = choice ? first : second;
        boolean below = cap > selected;
        return (policy & below) | (!policy & !below)
            | (policy & !below) | (!policy & below);
    }
}
