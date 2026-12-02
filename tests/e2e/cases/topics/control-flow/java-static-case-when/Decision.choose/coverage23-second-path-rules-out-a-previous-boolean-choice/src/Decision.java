class Decision {
    static int choose(boolean express, boolean member) {
        int quote = express ? (member ? 11 : 14) : (member ? 21 : 24);
        if (express) {
            if (member) return quote + 2;
            return quote - 1;
        }
        return quote;
    }
}
