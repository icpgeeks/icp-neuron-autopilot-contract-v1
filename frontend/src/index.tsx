import 'antd/dist/reset.css';
import {createRoot} from 'react-dom/client';
import {BrowserRouter} from 'react-router-dom';
import {AppEntryPoint} from './components/AppEntryPoint';
import './css/alert.css';
import './css/antd_overrides.css';
import './css/colors.css';
import './css/projectSpecific.css';
import './css/skeleton.css';
import './css/typography.css';
import './css/widget.css';

createRoot(document.getElementById('root')!).render(
    <BrowserRouter useTransitions={false}>
        <AppEntryPoint />
    </BrowserRouter>
);
