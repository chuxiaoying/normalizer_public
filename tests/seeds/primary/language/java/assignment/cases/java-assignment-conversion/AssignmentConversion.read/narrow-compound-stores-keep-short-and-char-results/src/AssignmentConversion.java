class AssignmentConversion {
    static int read(boolean chooseSigned) {
        short signed = 32767;
        signed += 1;
        char unsigned = 0;
        return chooseSigned ? signed : (unsigned -= 1);
    }
}
