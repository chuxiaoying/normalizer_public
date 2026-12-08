class Entry {
    static int run(boolean blocked) {
        if (blocked) throw "blocked";
        return 1;
    }
}
