class NestedLoop {
    static int count() {
        int teams = 4;
        int matches = 0;
        for (int home = 0; home < teams; home++) {
            for (int away = 0; away < home; away++) {
                matches += 1;
            }
        }
        return matches;
    }
}
