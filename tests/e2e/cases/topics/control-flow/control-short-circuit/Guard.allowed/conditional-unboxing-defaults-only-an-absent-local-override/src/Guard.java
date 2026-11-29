class Guard {
    static boolean allowed(boolean supplied, boolean approved) {
        Boolean flag = supplied ? approved : null;
        return flag == null ? true : flag;
    }
}
