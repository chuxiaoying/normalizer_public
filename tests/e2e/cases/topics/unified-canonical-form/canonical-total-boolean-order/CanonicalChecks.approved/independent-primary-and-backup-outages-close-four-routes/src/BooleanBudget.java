class BooleanBudget {
    static int classify(
        boolean northPrimaryDown, boolean northBackupDown,
        boolean southPrimaryDown, boolean southBackupDown,
        boolean eastPrimaryDown, boolean eastBackupDown,
        boolean westPrimaryDown, boolean westBackupDown
    ) {
        boolean outage = (northPrimaryDown & northBackupDown)
            | (southPrimaryDown & southBackupDown)
            | (eastPrimaryDown & eastBackupDown)
            | (westPrimaryDown & westBackupDown);
        return outage ? 1 : 2;
    }
}
