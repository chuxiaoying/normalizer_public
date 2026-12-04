class Decision {
    static int choose(int mode) {
        int selected = 5;
        switch (mode) {
            case 3: {
                int blocks = 8;
                selected = blocks + 11;
                break;
            }
            default:
                break;
        }
        return selected;
    }
}
