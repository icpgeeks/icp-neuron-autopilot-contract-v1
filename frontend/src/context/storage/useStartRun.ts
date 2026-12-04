import {useStorageContext} from './StorageProvider';

export const useStartRun = () => useStorageContext().startRunCommand;
