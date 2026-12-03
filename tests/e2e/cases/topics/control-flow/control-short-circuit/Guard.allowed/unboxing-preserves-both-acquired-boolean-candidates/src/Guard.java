class Guard {
    static boolean allowed(boolean first, boolean approved) {
        Boolean approval = approved;
        Boolean rejection = false;
        Boolean selected = first ? approval : rejection;
        return selected;
    }
}
