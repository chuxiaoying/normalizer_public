class Entry {
    static String choose(boolean useEast) {
        if (useEast) return "east";
        return "west";
    }
    static boolean run(boolean useEast) {
        return "east" == choose(useEast);
    }
}
