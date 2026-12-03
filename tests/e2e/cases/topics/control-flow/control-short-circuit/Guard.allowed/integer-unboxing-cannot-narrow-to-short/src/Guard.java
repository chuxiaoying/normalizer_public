class Guard {
    static int allowed() {
        Integer boxed = 17;
        short narrow = boxed;
        return narrow;
    }
}
