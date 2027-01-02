app-title = Programas
about-summary = Navegar, instalar e atualizar aplicativos e pacotes do sistema
translator-credits = sachesi

tab-explore = Explorar
tab-installed = Instalados
tab-updates = Atualizações
tab-updates-count = Atualizações ({ $count })
tab-updates-overflow = Atualizações (99+)

menu-software-sources = Fontes de software
menu-preferences = Preferências
menu-packages = Pacotes
menu-view = Visualizar
menu-go = Ir
menu-back = Voltar
menu-remove-unused-runtimes = Remover runtimes não utilizados
menu-source-filter = Filtro de fontes

shortcut-section-navigation = Navegação
shortcut-section-general = Geral
shortcut-search = Pesquisar
shortcut-refresh = Verificar atualizações
shortcut-explore = Explorar
shortcut-installed = Instalados
shortcut-updates = Atualizações
shortcut-preferences = Preferências

action-add = Adicionar
action-add-remote = Adicionar repositório…
action-add-source = Adicionar fonte
action-cancel = Cancelar
action-check-updates = Verificar atualizações
action-clear-search = Limpar pesquisa
action-close = Fechar
action-download-prepare = Baixar e preparar
action-install = Instalar
action-next-screenshot = Próxima captura
action-open = Abrir
action-open-updates = Abrir atualizações
action-previous-screenshot = Captura anterior
action-remove = Remover
action-remove-remote = Remover repositório
action-remove-unused = Remover não utilizados
action-restart = Reiniciar
action-restart-update = Reiniciar e atualizar
action-search = Pesquisar
action-uninstall = Desinstalar
action-update = Atualizar
action-update-all = Atualizar tudo
action-update-system = Atualizar sistema

loading-catalog = Carregando catálogo de software…
search-placeholder = Pesquisar aplicativos e pacotes
search-applications = Aplicativos
search-system-packages = Pacotes do sistema
search-system-packages-desc = Ferramentas de linha de comando e bibliotecas dos repositórios da distribuição
search-system-loading = Pesquisando pacotes do sistema…

filter-all = Todos
filter-all-sources = Todas as fontes
filter-installed = Instalados
source-flatpak = Flatpak
source-native = Sistema
scope-user = Usuário
scope-system = Sistema

badge-installed = Instalado
badge-security = Segurança
badge-unused = Não utilizado
badge-verified = Verificado

banner-offline = Offline. Conecte-se à internet para verificar atualizações ou instalar software
banner-offline-ready = { $count ->
    [one] { $count } atualização do sistema pronta para instalar ao reiniciar
   *[other] { $count } atualizações do sistema prontas para instalar ao reiniciar
}
banner-offline-completed = Atualizações do sistema instaladas
banner-offline-failed = Falha nas atualizações do sistema: { $detail }
offline-update-failed-fallback = A atualização offline não foi concluída
banner-native-unavailable = O gerenciamento de pacotes do sistema não está disponível neste sistema; exibindo apenas software Flatpak
banner-flatpak-unavailable = Flatpak não está disponível neste sistema; exibindo apenas pacotes do sistema
banner-no-backends = Nem PackageKit nem Flatpak está disponível neste sistema

explore-featured = Destaques
explore-categories = Categorias
explore-more = Mais aplicativos

cat-audio-video = Áudio e vídeo
cat-create = Criação
cat-develop = Desenvolvimento
cat-games = Jogos
cat-graphics = Gráficos
cat-network = Rede
cat-office = Escritório
cat-science = Ciência
cat-system = Sistema
cat-utilities = Utilitários
category-app-count = { $count ->
    [one] { $count } app
   *[other] { $count } apps
}

empty-catalog-title = Nenhum software disponível
empty-catalog-body = Ative um repositório Flatpak ou repositório da distribuição para navegar por softwares.
empty-category-title = Nenhum aplicativo nesta categoria
empty-category-body = Tente trocar as fontes ou verificar seus repositórios de software.
empty-search-title = Nenhum software correspondente
empty-search-body = Tente outro termo de pesquisa ou verifique suas fontes ativadas.
empty-installed-title = Nenhum aplicativo instalado
empty-installed-body = Os aplicativos que você instalar aparecem aqui.

installed-active-jobs = Operações ativas
installed-applications = Aplicativos instalados
installed-runtimes = Runtimes e complementos
runtimes-summary = { $count ->
    [one] { $count } runtime compartilhado ou complemento
   *[other] { $count } runtimes compartilhados e complementos
}
runtimes-unused-title = { $count ->
    [one] { $count } runtime não utilizado
   *[other] { $count } runtimes não utilizados
}
runtimes-unused-size = Liberar { $size } de espaço em disco
runtime-kind-addon = Complemento
runtime-kind-runtime = Runtime

updates-available-heading = Atualizações disponíveis
updates-applications = Atualizações de aplicativos
updates-system-group = Atualizações do sistema
updates-summary-count = { $count ->
    [one] { $count } atualização pronta
   *[other] { $count } atualizações prontas
}
updates-summary-size = { $count ->
    [one] { $count } atualização pronta · { $size }
   *[other] { $count } atualizações prontas · { $size }
}
updates-system-summary = { $count ->
    [one] { $count } pacote do sistema
   *[other] { $count } pacotes do sistema
}
updates-system-summary-size = { $count ->
    [one] { $count } pacote do sistema · { $size }
   *[other] { $count } pacotes do sistema · { $size }
}
updates-disabled-offline = Conecte-se à internet para baixar atualizações
updates-checking = Verificando atualizações…
updates-in-progress = Atualizando software…
updates-offline-explain = Baixa os pacotes e os instala com segurança ao reiniciar
updates-prepared-explain = Baixada e pronta para instalar ao reiniciar
updates-live-explain = Instala os pacotes do sistema imediatamente sem reiniciar
updates-system-prepared-title = Pronto para reiniciar
updates-system-prepare-title = Atualização offline do sistema
updates-system-live-title = Atualização de pacotes do sistema
updates-up-to-date-title = O software está atualizado
updates-up-to-date-checked = Última verificação: { $when }. Todos os aplicativos e pacotes do sistema estão atualizados.
updates-never-checked = Verifique atualizações para ver o que há de novo.
updates-check-failed-title = Não foi possível verificar atualizações
updates-check-failed-body = Verifique sua conexão de rede ou fontes de software e tente novamente.

details-title-fallback = Aplicativo
details-missing-title = Aplicativo não encontrado
details-missing-body = Este aplicativo não está em suas fontes de software ativadas.
details-no-source = Nenhuma fonte instalável está ativada no momento
details-eol-notice = Fim do suporte: { $reason }
details-description = Descrição
details-permissions = Permissões
details-information = Detalhes
details-whats-new = Novidades
details-open-screenshot = Ver captura
details-screenshot-unavailable = Captura indisponível
install-disabled-offline = Conecte-se à internet para instalar software

permissions-unsandboxed-title = Sem isolamento
permissions-unsandboxed-body = Instalado como pacote do sistema com acesso total aos seus arquivos e hardware
permissions-sandboxed-title = Em sandbox
permissions-sandboxed-body = Executa em um sandbox Flatpak isolado sem permissões extras
permissions-unknown-title = Permissões não carregadas
permissions-unknown-body = As permissões do sandbox não puderam ser verificadas antes da instalação

perm-host-fs-title = Acesso total ao sistema de arquivos
perm-host-fs-body = Pode ler e modificar arquivos em qualquer lugar do sistema
perm-host-fs-ro-title = Acesso somente leitura ao sistema de arquivos
perm-host-fs-ro-body = Pode ler arquivos em qualquer lugar do sistema
perm-home-fs-title = Acesso à pasta pessoal
perm-home-fs-body = Pode ler e gravar arquivos dentro da sua pasta pessoal
perm-home-fs-ro-title = Acesso somente leitura à pasta pessoal
perm-home-fs-ro-body = Pode ler arquivos dentro da sua pasta pessoal
perm-custom-fs-title = Acesso a pastas específicas
perm-custom-fs-ro-title = Acesso somente leitura a pastas
perm-sensitive-fs-title = Acesso a pastas sensíveis
perm-network-title = Acesso à rede
perm-network-body = Pode conectar-se à internet e à rede local
perm-x11-title = Janelas X11 herdadas
perm-x11-body = Usa X11 diretamente sem isolamento de exibição Wayland
perm-dbus-all-title = Acesso irrestrito ao D-Bus
perm-dbus-all-body = Pode se comunicar com qualquer serviço do sistema ou da sessão
perm-ssh-auth-title = Acesso ao agente SSH
perm-ssh-auth-body = Pode usar chaves mantidas pelo seu agente de autenticação SSH
perm-gpg-agent-title = Acesso ao agente GPG
perm-gpg-agent-body = Pode assinar ou descriptografar dados usando seu agente GPG
perm-pcsc-title = Acesso a cartões inteligentes
perm-pcsc-body = Pode se comunicar com cartões inteligentes e chaves de segurança
perm-cups-title = Acesso à impressão
perm-cups-body = Pode enviar trabalhos de impressão para impressoras configuradas
perm-audio-title = Acesso de áudio
perm-audio-body = Pode reproduzir ou gravar som
perm-devices-all-title = Acesso total a dispositivos
perm-devices-all-body = Pode acessar câmeras, controles de entrada e dispositivos USB
perm-gpu-title = Aceleração de GPU
perm-gpu-body = Usa renderização gráfica por hardware
perm-kvm-title = Acesso à virtualização por hardware
perm-kvm-body = Pode acessar dispositivos de virtualização KVM
perm-devel-title = Depuração e rastreamento de processos
perm-devel-body = Pode anexar depuradores e inspecionar outros processos isolados
perm-host-exec-title = Execução de comandos no host
perm-host-exec-body = Pode executar comandos fora do sandbox via auxiliar de sessão Flatpak
perm-session-bus-title = Acesso a serviços da sessão
perm-system-bus-title = Acesso a serviços do sistema

origin-flatpak-label = Flatpak ({ $remote } · { $scope })
origin-native-plain = Pacote do sistema
origin-native-repo = Pacote do sistema ({ $repo })
age-rating-all = Livre

detail-version = Versão
detail-download-size = Tamanho do download
detail-installed-size = Tamanho instalado
detail-source = Fonte
detail-license = Licença
detail-age-rating = Classificação indicativa

link-website = Site
link-bugtracker = Rastreador de erros
link-donate = Doar
link-source-code = Código-fonte

local-kind-flatpakref = Referência de aplicativo Flatpak
local-kind-flatpakrepo = Configuração de repositório Flatpak
local-kind-flatpak-bundle = Pacote offline Flatpak
local-kind-rpm = Pacote do sistema RPM
local-kind-deb = Pacote do sistema Debian
local-unsigned-warning = Este pacote não é assinado por uma fonte de software confiável. Instale-o apenas se confiar na sua procedência.
local-file-path = Arquivo
local-file-size = Tamanho do arquivo
local-remote-url = URL do repositório
flatpak-install-scope = Escopo de instalação
local-native-unavailable = A instalação de pacotes do sistema não está disponível neste sistema
local-flatpak-unavailable = Flatpak não está disponível neste sistema
local-busy-wait = Aguarde a conclusão das operações em andamento
local-bundle-origin = Origem: { $origin }
local-package-fallback = Pacote

dialog-software-sources = Fontes de software
dialog-add-remote = Adicionar repositório Flatpak
dialog-preferences = Preferências

sources-flatpak-section = Repositórios Flatpak
sources-native-section = Repositórios do sistema
sources-no-flatpak-remotes = Nenhum repositório Flatpak configurado
sources-no-flatpak-remotes-body = Adicione um repositório remoto para navegar por aplicativos Flatpak
sources-native-unavailable-title = Repositórios do sistema indisponíveis
sources-flatpak-unavailable-title = Flatpak indisponível
sources-no-native-repos = Nenhum repositório do sistema encontrado

remote-name-label = Nome
remote-url-label = URL do repositório
remote-url-hint = Informe um nome de repositório e uma URL https://
remote-name-invalid = O nome do repositório pode conter apenas letras, dígitos, '.', '-' e '_'

pref-page-general = Geral
pref-page-updates = Atualizações
pref-section-sources = Fontes e pesquisa
pref-section-updates = Comportamento de atualizações
pref-preferred-source = Fonte preferida
pref-preferred-source-desc = Fonte padrão quando um aplicativo está disponível no Flatpak e nos repositórios do sistema
pref-flatpak-scope = Escopo padrão do Flatpak
pref-flatpak-scope-desc = Instalar novos aplicativos Flatpak para sua conta de usuário ou para todo o sistema
pref-show-system-packages = Pacotes do sistema na pesquisa
pref-show-system-packages-desc = Incluir pacotes de linha de comando não gráficos em uma seção secundária de pesquisa
pref-auto-check = Verificar automaticamente
pref-auto-check-desc = Executar verificações periódicas em segundo plano usando o temporizador de usuário systemd
pref-check-interval = Intervalo de verificação
pref-check-interval-desc = Com que frequência buscar novas atualizações em segundo plano
pref-check-interval-disabled = Ative a verificação automática para alterar o intervalo
pref-skip-metered = Ignorar conexões limitadas
pref-skip-metered-desc = Evitar verificações automáticas em redes móveis ou limitadas
pref-native-offline = Instalar atualizações do sistema offline
pref-native-offline-desc = Baixar atualizações do sistema e instalá-las com segurança durante a reinicialização
interval-6h = A cada 6 horas
interval-daily = Diariamente
interval-weekly = Semanalmente

job-queued = Na fila
job-authorizing = Aguardando autorização…
job-canceling = Cancelando…
job-working = Em andamento…
job-cannot-cancel = Não é possível cancelar durante esta etapa
job-flatpak-updates = Atualizações Flatpak
job-flatpak-system-updates = Atualizações do sistema Flatpak
job-unused-runtimes = Runtimes não utilizados
error-partial-update-failed = { $count ->
    [one] { $count } atualização falhou: { $detail }
   *[other] { $count } atualizações falharam: { $detail }
}

alert-uninstall-title = Desinstalar { $name }?
alert-uninstall-body-source = Isso remove { $source }. Você pode reinstalar este aplicativo a qualquer momento.
alert-uninstall-dependents-source = Remover { $source } também removerá pacotes dependentes: { $packages }.
uninstall-delete-data = Excluir dados e configurações do aplicativo
alert-remove-remote-title = Remover { $name }?
alert-remove-remote-body = Os aplicativos deste repositório deixarão de receber atualizações.
alert-restart-title = Reiniciar e instalar atualizações?
alert-restart-body = { $count ->
    [one] Seu computador será reiniciado para instalar { $count } atualização do sistema preparada.
   *[other] Seu computador será reiniciado para instalar { $count } atualizações do sistema preparadas.
}
alert-remove-unused-title = { $count ->
    [one] Remover { $count } runtime não utilizado?
   *[other] Remover { $count } runtimes não utilizados?
}
alert-remove-unused-body = { $count ->
    [one] Isso remove { $count } runtime não utilizado e libera { $size } de espaço em disco. Aplicativos que precisarem dele depois o baixarão novamente.
   *[other] Isso remove { $count } runtimes não utilizados e libera { $size } de espaço em disco. Aplicativos que precisarem deles depois os baixarão novamente.
}

toast-operation-canceled = Operação cancelada
toast-auth-canceled = Autorização cancelada
toast-sources-updated = Fontes de software atualizadas
toast-restarting-for-updates = Reiniciando para instalar atualizações…
toast-app-not-found = Não foi possível encontrar o aplicativo { $id }
toast-launch-failed = Não foi possível abrir { $name }
toast-invalid-link = Link bloqueado por esquema não compatível
toast-installed = { $name } instalado
toast-uninstalled = { $name } desinstalado
toast-updated = { $name } atualizado
toast-already-up-to-date = { $name } já está atualizado
toast-unused-removed = Runtimes não utilizados removidos
toast-offline-ready = Atualizações do sistema prontas para instalar ao reiniciar
toast-remote-added = { $name } adicionado

size-bytes = { $count ->
    [one] { $count } byte
   *[other] { $count } bytes
}
size-kb = { $value } KB
size-mb = { $value } MB
size-gb = { $value } GB

notification-updates-title = Atualizações de software disponíveis
notification-updates-body = { $count ->
    [one] { $count } atualização de software está pronta para instalar.
   *[other] { $count } atualizações de software estão prontas para instalar.
}
notification-updates-security-body = { $count ->
    [one] { $count } atualização pronta, incluindo { $security } de segurança.
   *[other] { $security ->
        [one] { $count } atualizações prontas, incluindo { $security } atualização de segurança.
       *[other] { $count } atualizações prontas, incluindo { $security } atualizações de segurança.
    }
}
notification-install-complete-title = Instalação concluída
notification-remove-complete-title = Desinstalação concluída
notification-update-complete-title = Software atualizado
notification-offline-ready-title = Reiniciar para instalar atualizações
